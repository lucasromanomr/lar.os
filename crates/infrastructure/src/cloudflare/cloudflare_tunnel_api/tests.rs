//! Cloudflare adapter tests against a local HTTP fixture.

#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex as StdMutex};

use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{TunnelApi, TunnelToken};
use lar_domain::gateway::Hostname;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::*;

/// Answers each request with the next canned body; records "METHOD path"
/// and, for requests with one, the JSON body.
async fn fake_api(bodies: Vec<(u16, &'static str)>) -> (String, Arc<StdMutex<Vec<String>>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(StdMutex::new(Vec::new()));
    let log = seen.clone();
    tokio::spawn(async move {
        for (status, body) in bodies {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            let request = loop {
                let n = socket.read(&mut chunk).await.unwrap();
                buf.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&buf).to_string();
                if let Some((head, rest)) = text.split_once("\r\n\r\n") {
                    let length = head
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length: ")
                                .map(str::to_owned)
                        })
                        .and_then(|v| v.trim().parse::<usize>().ok())
                        .unwrap_or(0);
                    if rest.len() >= length || n == 0 {
                        break (head.to_owned(), rest.to_owned());
                    }
                }
            };
            let auth = format!("Bearer {}", token().expose());
            assert!(
                request
                    .0
                    .lines()
                    .any(|line| line.split_once(':').is_some_and(|(name, value)| {
                        name.eq_ignore_ascii_case("authorization") && value.trim() == auth
                    }))
            );
            let line = request.0.lines().next().unwrap_or_default();
            let mut entry = line.rsplit_once(' ').unwrap().0.to_owned();
            if !request.1.is_empty() {
                entry = format!("{entry} {}", request.1);
            }
            log.lock().unwrap().push(entry);
            let reply = format!(
                "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(reply.as_bytes()).await.unwrap();
        }
    });
    (base, seen)
}

fn token() -> ApiToken {
    ApiToken::from_grant(&"fixture.oauth~+/=".repeat(20)).unwrap()
}

fn tunnel() -> TunnelToken {
    use base64::Engine;
    let raw = base64::engine::general_purpose::STANDARD
        .encode(r#"{"a":"acc1","t":"6ff42ae2-765d-4adf-8112-31c55c1551ef","s":"c2VjcmV0"}"#);
    TunnelToken::parse(&raw).unwrap()
}

#[tokio::test]
async fn adds_a_rule_keeping_the_rest_of_the_config() {
    let (base, seen) = fake_api(vec![
        (
            200,
            r#"{"success":true,"result":{"config":{"ingress":[{"service":"http_status:404"}],"warp-routing":{"enabled":false}}}}"#,
        ),
        (200, r#"{"success":true,"result":{}}"#),
    ])
    .await;
    let api = CloudflareTunnelApi::with_endpoint(&base).unwrap();
    api.add_ingress(&token(), &tunnel(), "lar.example.com", "http://127.0.0.1:3000")
        .await
        .unwrap();
    let seen = seen.lock().unwrap();
    let path = "/accounts/acc1/cfd_tunnel/6ff42ae2-765d-4adf-8112-31c55c1551ef/configurations";
    assert_eq!(seen[0], format!("GET {path}"));
    let (method, body) = seen[1].split_once(' ').unwrap();
    let (put_path, json_body) = body.split_once(' ').unwrap();
    assert_eq!((method, put_path), ("PUT", path));
    let sent: Value = serde_json::from_str(json_body).unwrap();
    assert_eq!(
        sent,
        json!({"config": {
            "ingress": [
                {"hostname": "lar.example.com", "service": "http://127.0.0.1:3000"},
                {"service": "http_status:404"}
            ],
            "warp-routing": {"enabled": false}
        }})
    );
}

#[tokio::test]
async fn zones_records_and_connections() {
    let (base, seen) = fake_api(vec![
        (
            200,
            r#"{"success":true,"result":[{"id":"z1","name":"example.com","status":"active"}]}"#,
        ),
        (
            200,
            r#"{"success":true,"result":[{"id":"r9","name":"a.example.com","type":"A","content":"203.0.113.9"}]}"#,
        ),
        (200, r#"{"success":true,"result":{"id":"r10"}}"#),
        (
            200,
            r#"{"success":true,"result":{"id":"t","name":"LarOS\u0000 Home","connections":[{},{}]}}"#,
        ),
        (
            404,
            r#"{"success":false,"errors":[{"message":"Record not found"}],"result":null}"#,
        ),
    ])
    .await;
    let api = CloudflareTunnelApi::with_endpoint(&base).unwrap();
    let zones = api.zones(&token()).await.unwrap();
    assert_eq!(
        zones,
        vec![Zone {
            id: "z1".into(),
            name: "example.com".into()
        }]
    );
    let found = api
        .find_record(&token(), "z1", "a.example.com")
        .await
        .unwrap()
        .unwrap();
    assert_eq!((found.id.as_str(), found.kind.as_str()), ("r9", "A"));
    let id = api
        .create_cname(&token(), "z1", "b.example.com", "x.cfargotunnel.com")
        .await
        .unwrap();
    assert_eq!(id, "r10");
    let details = api.details(&token(), &tunnel()).await.unwrap();
    assert_eq!(details.connections, 2);
    assert_eq!(details.name.unwrap().as_str(), "LarOS Home");
    api.delete_record(&token(), "z1", "gone").await.unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(seen[0], "GET /zones?per_page=50");
    assert_eq!(seen[1], "GET /zones/z1/dns_records?name=a.example.com");
    assert!(seen[2].starts_with("POST /zones/z1/dns_records {"));
    assert!(seen[2].contains(r#""proxied":true"#));
    assert_eq!(seen[4], "DELETE /zones/z1/dns_records/gone");
}

#[tokio::test]
async fn wildcard_dns_lookup_uses_the_exact_returned_name() {
    let (base, _) = fake_api(vec![
        (200, r#"{"success":true,"result":[
            {"id":"unrelated","name":"a.example.com","type":"A","content":"203.0.113.9"},
            {"id":"exact","name":"*.example.com","type":"CNAME","content":"t.cfargotunnel.com","proxied":true}
        ]}"#),
        (200, r#"{"success":true,"result":[
            {"id":"different","name":"*.other.example.com","type":"CNAME","content":"t.cfargotunnel.com","proxied":true}
        ]}"#),
    ]).await;
    let api = CloudflareTunnelApi::with_endpoint(&base).unwrap();
    let found = api
        .find_record(&token(), "z1", "*.example.com")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.id, "exact");
    assert!(found.proxied);
    assert!(
        api.find_record(&token(), "z1", "*.example.com")
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn refused_token_is_invalid() {
    let (base, _) = fake_api(vec![(
        403,
        r#"{"success":false,"errors":[{"message":"Authentication error"}],"result":null}"#,
    )])
    .await;
    let api = CloudflareTunnelApi::with_endpoint(&base).unwrap();
    let err = api.check_tunnel(&token(), &tunnel()).await.unwrap_err();
    assert!(matches!(err, DomainError::Invalid(m) if m.contains("Authentication error")));
}

#[tokio::test]
async fn counts_connected_client_ids_instead_of_edges() {
    let (base, _) = fake_api(vec![
        (
            200,
            r#"{"success":true,"result":{"connections":[
            {"client_id":"one"}, {"client_id":"one"}, {"client_id":"one"}, {"client_id":"one"},
            {"client_id":"offline","is_pending_reconnect":true}
        ]}}"#,
        ),
        (
            200,
            r#"{"success":true,"result":{"connections":[{"client_id":"one"},{"client_id":"two"}]}}"#,
        ),
        (
            200,
            r#"{"success":true,"result":{"connections":[{"client_id":"one"},{}]}}"#,
        ),
    ])
    .await;
    let api = CloudflareTunnelApi::with_endpoint(&base).unwrap();
    assert_eq!(api.connected_clients(&token(), &tunnel()).await.unwrap(), 1);
    assert_eq!(api.connected_clients(&token(), &tunnel()).await.unwrap(), 2);
    assert_eq!(
        api.connected_clients(&token(), &tunnel())
            .await
            .unwrap_err()
            .code(),
        Some("app_addresses_connector_identity_unavailable")
    );
}

#[tokio::test]
async fn adoption_and_restore_keep_the_position_access_and_unrelated_config() {
    const ORIGINAL: &str = r#"{"success":true,"result":{"config":{"warp-routing":{"enabled":false},"ingress":[
        {"hostname":"pihole.example.com","service":"http://192.168.1.12:8080","originRequest":{"access":{"required":true}}},
        {"hostname":"lar.example.com","service":"http://192.168.1.12","path":"^/settings","originRequest":{"connectTimeout":3,"access":{"required":true}}},
        {"service":"http_status:404"}
    ]}}}"#;
    const REWRITTEN: &str = r#"{"success":true,"result":{"config":{"warp-routing":{"enabled":false},"ingress":[
        {"hostname":"pihole.example.com","service":"http://192.168.1.12:8080","originRequest":{"access":{"required":true}}},
        {"hostname":"lar.example.com","service":"http://127.0.0.1:80","path":"^/settings","originRequest":{"connectTimeout":3,"access":{"required":true}}},
        {"service":"http_status:404"}
    ]}}}"#;
    const OK: &str = r#"{"success":true,"result":{}}"#;
    let (base, seen) = fake_api(vec![
        (200, ORIGINAL),
        (200, ORIGINAL),
        (200, OK),
        (200, REWRITTEN),
        (200, OK),
    ])
    .await;
    let api = CloudflareTunnelApi::with_endpoint(&base).unwrap();
    let token = token();
    let tunnel = tunnel();
    let rules = api.ingress(&token, &tunnel).await.unwrap();
    let host = Hostname::parse("lar.example.com").unwrap();
    assert_eq!(rules[1].hostname.as_deref(), Some(host.as_str()));
    let snapshot = &rules[1].snapshot;
    let loopback = "http://127.0.0.1:80";
    api.adopt_ingress(&token, &tunnel, &host, snapshot, loopback)
        .await
        .unwrap();
    api.restore_ingress(&token, &tunnel, snapshot, loopback)
        .await
        .unwrap();

    let seen = seen.lock().unwrap();
    for (index, expected) in [(2, REWRITTEN), (4, ORIGINAL)] {
        let (_, _, body) = {
            let mut parts = seen[index].splitn(3, ' ');
            (
                parts.next().unwrap(),
                parts.next().unwrap(),
                parts.next().unwrap(),
            )
        };
        let sent: Value = serde_json::from_str(body).unwrap();
        let expected: Value = serde_json::from_str(expected).unwrap();
        assert_eq!(sent["config"], expected["result"]["config"]);
    }
}

mod cleanup;
mod setup;

mod http_policy;
