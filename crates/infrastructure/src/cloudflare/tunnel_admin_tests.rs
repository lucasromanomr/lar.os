//! Recorded HTTP interactions for Cloudflare tunnel administration.

use std::sync::{Arc, Mutex};

use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{TunnelAdmin, reaches_laros};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::CloudflareTunnelAdmin;

const ID: &str = "6ff42ae2-765d-4adf-8112-31c55c1551ef";
const TUNNEL_TOKEN: &str =
    "eyJhIjoiYWNjIiwidCI6IjZmZjQyYWUyLTc2NWQtNGFkZi04MTEyLTMxYzU1YzE1NTFlZiIsInMiOiJjMlZqIn0=";

fn token() -> ApiToken {
    ApiToken::from_grant(&"fixture.oauth~+/=".repeat(20)).unwrap()
}

fn ok(result: Value) -> (u16, Value) {
    (200, json!({"success":true, "result":result}))
}

type Requests = Arc<Mutex<Vec<(String, String)>>>;

async fn fake_api(responses: Vec<(u16, Value)>) -> (CloudflareTunnelAdmin, Requests) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let adapter =
        CloudflareTunnelAdmin::with_endpoint(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let requests = Requests::default();
    let log = requests.clone();
    tokio::spawn(async move {
        for (status, body) in responses {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut bytes = Vec::new();
            let mut buf = [0_u8; 1024];
            loop {
                let count = socket.read(&mut buf).await.unwrap();
                assert!(count > 0, "incomplete HTTP request");
                bytes.extend_from_slice(&buf[..count]);
                let text = String::from_utf8_lossy(&bytes);
                if let Some((headers, body)) = text.split_once("\r\n\r\n") {
                    let len = headers
                        .lines()
                        .filter_map(|line| line.split_once(':'))
                        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                        .map_or(0, |(_, value)| value.trim().parse::<usize>().unwrap());
                    if body.len() >= len {
                        let auth = format!("authorization: Bearer {}", token().expose());
                        assert!(headers.lines().any(|line| line.eq_ignore_ascii_case(&auth)));
                        // Record the method, path and payload without authorization.
                        let line = headers.lines().next().unwrap().rsplit_once(' ').unwrap().0;
                        log.lock().unwrap().push((line.into(), body.into()));
                        break;
                    }
                }
            }
            let body = body.to_string();
            let reply = format!(
                "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(reply.as_bytes()).await.unwrap();
        }
    });
    (adapter, requests)
}

#[tokio::test]
async fn reuse_reads_handmade_ingress_and_token_without_touching_dns_or_configuration() {
    let mut ingress = vec![json!({
        "hostname": "laros.example.com", "service": "http://192.0.2.4:3000",
        "originRequest": {"httpHostHeader":"laros.example.com"},
    })];
    for app in 1..=6 {
        ingress.push(json!({
            "hostname": format!("app{app}.example.com"), "service": format!("http://192.0.2.4:{}", 3000 + app),
            "originRequest": {"connectTimeout":10, "access":{"required": true,"teamName":"example"}},
        }));
    }
    ingress.push(json!({"service":"http_status:404"}));
    let (api, seen) = fake_api(vec![
        ok(json!([{"id":"zone","status":"active","account":{"id":"acc","name":"Example"}}])),
        ok(json!([{"id":"record","type":"CNAME"}])),
        ok(json!([{"id":ID,"name":"Handmade","config_src":"cloudflare","status":"healthy"}])),
        ok(json!({"config":{"ingress":ingress}})),
        ok(json!(TUNNEL_TOKEN)),
    ])
    .await;
    let token = token();
    let zone = api.zones(&token, None).await.unwrap().pop().unwrap();
    let account = zone.account.unwrap();
    assert!(zone.active);
    api.check_dns(&token, &zone.id).await.unwrap();
    let tunnels = api.tunnels(&token, &account.id).await.unwrap();
    assert!(tunnels[0].connector_running);
    let pairs = api.ingress(&token, &account.id, &tunnels[0].id).await.unwrap();
    assert_eq!(pairs.len(), 7);
    let ips = ["192.0.2.4".parse().unwrap()];
    let hosts: Vec<_> = pairs
        .into_iter()
        .filter(|(_, service)| reaches_laros(service, 3000, &ips))
        .map(|(hostname, _)| hostname)
        .collect();
    assert_eq!(hosts, ["laros.example.com"]);
    let connector_token = api
        .connector_token(&token, &account.id, &tunnels[0].id)
        .await
        .unwrap();
    assert_eq!(connector_token.tunnel_id(), ID);
    assert!(!format!("{connector_token:?}").contains(TUNNEL_TOKEN));

    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 5);
    assert!(
        seen.iter()
            .all(|(line, body)| line.starts_with("GET ") && body.is_empty())
    );
    assert!(seen[1].0.starts_with("GET /zones/zone/dns_records?"));
    assert_eq!(
        seen[3].0,
        format!("GET /accounts/acc/cfd_tunnel/{ID}/configurations")
    );
    assert_eq!(seen[4].0, format!("GET /accounts/acc/cfd_tunnel/{ID}/token"));
}

fn page(result: Value, total_pages: usize) -> (u16, Value) {
    (
        200,
        json!({"success":true, "result":result, "result_info":{"total_pages":total_pages}}),
    )
}

#[tokio::test]
async fn paginates_zones_accounts_and_tunnels_and_reads_management_flags() {
    let (api, seen) = fake_api(vec![
        page(json!([{"id":"zone1","status":"pending"}]), 2),
        page(json!([{"id":"zone2","status":"active"}]), 2),
        page(json!([{"id":"acc","name":"Example"}]), 2),
        page(json!([{"id":"other","name":"Other"}]), 2),
        page(json!([{"id":"one","name":"Local","remote_config":false,"connections":[{}]}]), 2),
        page(json!([
            {"id":"two","name":"Dashboard","config_src":"cloudflare","remote_config":false,"status":"degraded"},
            {"id":"three","name":"Local","config_src":"local","remote_config":true,"status":"down"}
        ]), 2),
    ]).await;
    let token = token();
    let zones = api.zones(&token, Some("acc")).await.unwrap();
    assert!(!zones[0].active && zones[1].active);
    assert_eq!(api.accounts(&token).await.unwrap().len(), 2);
    let tunnels = api.tunnels(&token, "acc").await.unwrap();
    assert_eq!(
        tunnels
            .iter()
            .map(|t| (t.managed_locally, t.connector_running))
            .collect::<Vec<_>>(),
        [(true, true), (false, true), (true, false)]
    );
    let seen = seen.lock().unwrap();
    assert!(seen[0].0.contains("account.id=acc"));
    assert_eq!(seen.len(), 6);
    for pair in seen.as_chunks::<2>().0 {
        assert!(pair[0].0.contains("page=1&"));
        assert!(pair[1].0.contains("page=2&"));
    }
    assert!(seen[4].0.contains("is_deleted=false"));
}

#[tokio::test]
async fn a_pagination_cap_is_an_error_and_short_pages_finish() {
    let response = page(json!([{"id":"acc","name":"Example"}]), 101);
    let (api, seen) = fake_api(vec![response; 100]).await;
    let error = api.accounts(&token()).await.unwrap_err();
    assert!(error.to_string().contains("pagination limit"));
    assert_eq!(seen.lock().unwrap().len(), 100);
    let (api, seen) = fake_api(vec![ok(json!([{"id":"acc","name":"Example"}]))]).await;
    assert_eq!(api.accounts(&token()).await.unwrap().len(), 1);
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn permission_errors_and_token_failures_are_safe_to_display() {
    let message = json!({"success":false,"errors":[{"message":"synthetic-secret-in-response"}]});
    let (api, seen) = fake_api(vec![
        (401, message.clone()),
        (403, message.clone()),
        (404, message.clone()),
        (403, message.clone()),
        (403, message.clone()),
        (403, message.clone()),
        (403, message.clone()),
        (400, message),
        (
            400,
            json!({"success":false, "errors":[{"code":6003,"error_chain":[{"code":6111}]}]}),
        ),
    ])
    .await;
    let token = token();
    assert_eq!(
        api.zones(&token, None).await.unwrap_err().code(),
        Some("cloudflare_token_refused")
    );
    for _ in 0..2 {
        assert_eq!(
            api.check_tunnel(&token, "acc", ID).await.unwrap_err().code(),
            Some("cloudflare_tunnel_unreadable")
        );
    }
    assert_eq!(
        api.check_dns(&token, "zone").await.unwrap_err().code(),
        Some("cloudflare_dns_permission")
    );
    assert_eq!(
        api.tunnels(&token, "acc").await.unwrap_err().code(),
        Some("cloudflare_tunnel_permission")
    );
    assert_eq!(
        api.ingress(&token, "acc", ID).await.unwrap_err().code(),
        Some("cloudflare_tunnel_permission")
    );
    assert_eq!(
        api.create(&token, "acc", "Example").await.unwrap_err().code(),
        Some("cloudflare_tunnel_permission")
    );
    let error = api.connector_token(&token, "acc", ID).await.unwrap_err();
    assert!(!format!("{error:?} {error}").contains("synthetic-secret-in-response"));
    for bad in ["../other", ".", "one/two", "x%2Fy", "one?two", ""] {
        assert!(api.ingress(&token, "acc", bad).await.is_err());
        assert!(api.tunnels(&token, bad).await.is_err());
        assert!(api.check_dns(&token, bad).await.is_err());
    }
    assert_eq!(
        api.zones(&token, None).await.unwrap_err().code(),
        Some("cloudflare_token_refused"),
    );
    assert_eq!(seen.lock().unwrap().len(), 9);
}

#[tokio::test]
async fn create_detects_name_conflicts_and_delete_accepts_gone_tunnel() {
    let (api, seen) = fake_api(vec![
        (
            400,
            json!({"success":false,"errors":[{"message":"tunnel with name already exists"}]}),
        ),
        ok(json!({"id":ID})),
        (404, json!({"success":false})),
        (404, json!({"success":false})),
    ])
    .await;
    let token = token();
    assert_eq!(
        api.create(&token, "acc", "LarOS example.com").await.unwrap(),
        None
    );
    assert_eq!(
        api.create(&token, "acc", "LarOS example.com 2")
            .await
            .unwrap()
            .as_deref(),
        Some(ID)
    );
    api.clean_connections(&token, "acc", ID).await.unwrap();
    api.delete(&token, "acc", ID).await.unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&seen[0].1).unwrap(),
        json!({"name":"LarOS example.com","config_src":"cloudflare"})
    );
    assert_eq!(
        seen[2].0,
        format!("DELETE /accounts/acc/cfd_tunnel/{ID}/connections")
    );
    assert_eq!(seen[3].0, format!("DELETE /accounts/acc/cfd_tunnel/{ID}"));
}

#[tokio::test]
async fn missing_tunnel_configuration_counts_as_empty_ingress_and_other_errors_abort() {
    let (api, seen) = fake_api(vec![
        (404, json!({"success":false})),
        ok(json!({"config":{"ingress":[
            {"hostname":"laros.example.com","service":"http://localhost:3000"}
        ]}})),
        (500, json!({"success":false})),
    ])
    .await;
    let token = token();
    assert!(api.ingress(&token, "acc", "old").await.unwrap().is_empty());
    assert_eq!(
        api.ingress(&token, "acc", ID).await.unwrap(),
        [("laros.example.com".into(), "http://localhost:3000".into())]
    );
    assert!(api.ingress(&token, "acc", "unavailable").await.is_err());
    assert_eq!(
        seen.lock().unwrap()[0].0,
        "GET /accounts/acc/cfd_tunnel/old/configurations"
    );
}
