//! Cloudflare API adapter for publishing: zones, the tunnel's remotely managed
//! ingress rules, and the `CNAME` records pointing at the tunnel.

use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{DnsRecord, TunnelApi, TunnelToken, Zone};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Mutex;

const API: &str = "https://api.cloudflare.com/client/v4";
/// The rule every ingress list must end with: anything unmatched gets a 404.
const CATCH_ALL: &str = "http_status:404";

/// Cloudflare's API with a scoped token. Publishing needs "Zone: DNS: Edit"
/// and "Account: Cloudflare Tunnel: Edit", and the tunnel must be managed
/// from the dashboard (Cloudflare refuses to configure local-config tunnels).
#[derive(Debug)]
pub struct CloudflareTunnelApi {
    http: reqwest::Client,
    api: String,
    /// Ingress changes are read-modify-write of one document: one at a time.
    ingress_lock: Mutex<()>,
}

impl CloudflareTunnelApi {
    pub fn new() -> Result<Self, DomainError> {
        Self::with_endpoint(API)
    }

    /// For tests: another API base URL.
    pub fn with_endpoint(api: &str) -> Result<Self, DomainError> {
        crate::certificates::install_crypto_provider();
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("lar")
            .build()
            .map_err(|e| DomainError::external("http client", e))?;
        Ok(Self {
            http,
            api: api.trim_end_matches('/').to_owned(),
            ingress_lock: Mutex::new(()),
        })
    }

    /// Sends the request and unwraps Cloudflare's `{success, result, errors}` envelope.
    async fn call<T: for<'de> Deserialize<'de>>(
        &self,
        req: reqwest::RequestBuilder,
        token: &ApiToken,
    ) -> Result<T, DomainError> {
        let res = req
            .bearer_auth(token.expose())
            .send()
            .await
            .map_err(|_| DomainError::external("cloudflare", "API request failed"))?;
        let status = res.status();
        let body: Envelope<T> = res
            .json()
            .await
            .map_err(|_| DomainError::external("cloudflare", "invalid API response"))?;
        match body.result {
            Some(result) if status.is_success() && body.success => Ok(result),
            _ => {
                let message = body
                    .errors
                    .first()
                    .map_or_else(|| status.to_string(), |e| e.message.clone());
                if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
                    Err(DomainError::Invalid(format!(
                        "Cloudflare refused the token: {message}"
                    )))
                } else {
                    Err(DomainError::external("cloudflare", message))
                }
            }
        }
    }

    fn tunnel_url(&self, tunnel: &TunnelToken) -> String {
        format!(
            "{}/accounts/{}/cfd_tunnel/{}",
            self.api,
            tunnel.account_id(),
            tunnel.tunnel_id()
        )
    }

    async fn config(&self, token: &ApiToken, tunnel: &TunnelToken) -> Result<Value, DomainError> {
        let req = self
            .http
            .get(format!("{}/configurations", self.tunnel_url(tunnel)));
        let current: Configuration = self.call(req, token).await?;
        Ok(current.config.unwrap_or_else(|| json!({})))
    }

    /// Applies `change` to the ingress list and stores the whole configuration
    /// back, keeping every field Lar does not know about.
    async fn edit_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        change: impl FnOnce(Vec<Value>) -> Vec<Value>,
    ) -> Result<(), DomainError> {
        let _guard = self.ingress_lock.lock().await;
        let mut config = self.config(token, tunnel).await?;
        let rules = config
            .get("ingress")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        config["ingress"] = Value::Array(change(rules));
        let req = self
            .http
            .put(format!("{}/configurations", self.tunnel_url(tunnel)))
            .json(&json!({ "config": config }));
        let _: Value = self.call(req, token).await?;
        Ok(())
    }
}

#[derive(Deserialize)]
struct Envelope<T> {
    success: bool,
    result: Option<T>,
    #[serde(default)]
    errors: Vec<ApiMessage>,
}

#[derive(Deserialize)]
struct ApiMessage {
    message: String,
}

#[derive(Deserialize)]
struct Configuration {
    config: Option<Value>,
}

#[derive(Deserialize)]
struct Tunnel {
    #[serde(default)]
    connections: Vec<Value>,
}

#[derive(Deserialize)]
struct ZoneRow {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct RecordRow {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    content: String,
}

#[derive(Deserialize)]
struct Created {
    id: String,
}

fn hostname_of(rule: &Value) -> Option<&str> {
    rule.get("hostname").and_then(Value::as_str)
}

/// `rules` with `hostname` sent to `service`. The new rule goes first:
/// `cloudflared` uses the first rule that matches, so a wildcard or path rule
/// written by hand must not take the name past LarOS's gate. Older rules for the
/// exact name are dropped, and a catch-all is added when the list had none.
fn with_rule(rules: Vec<Value>, hostname: &str, service: &str) -> Vec<Value> {
    let mut rules = without_rule(rules, hostname);
    rules.insert(0, json!({ "hostname": hostname, "service": service }));
    if rules.iter().all(|r| hostname_of(r).is_some()) {
        rules.push(json!({ "service": CATCH_ALL }));
    }
    rules
}

/// `rules` without the rule for `hostname`.
fn without_rule(mut rules: Vec<Value>, hostname: &str) -> Vec<Value> {
    rules.retain(|r| !hostname_of(r).is_some_and(|h| h.eq_ignore_ascii_case(hostname)));
    rules
}

#[async_trait]
impl TunnelApi for CloudflareTunnelApi {
    async fn zones(&self, token: &ApiToken) -> Result<Vec<Zone>, DomainError> {
        // shortcut: first 50 zones only; enough for a home server's domains.
        let req = self
            .http
            .get(format!("{}/zones", self.api))
            .query(&[("per_page", "50")]);
        let rows: Vec<ZoneRow> = self.call(req, token).await?;
        Ok(rows
            .into_iter()
            .map(|z| Zone {
                id: z.id,
                name: z.name,
            })
            .collect())
    }

    async fn check_tunnel(&self, token: &ApiToken, tunnel: &TunnelToken) -> Result<(), DomainError> {
        self.config(token, tunnel).await.map(drop)
    }

    async fn connections(&self, token: &ApiToken, tunnel: &TunnelToken) -> Result<u32, DomainError> {
        let found: Tunnel = self.call(self.http.get(self.tunnel_url(tunnel)), token).await?;
        Ok(u32::try_from(found.connections.len()).unwrap_or(u32::MAX))
    }

    async fn add_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        hostname: &str,
        service: &str,
    ) -> Result<(), DomainError> {
        self.edit_ingress(token, tunnel, |rules| with_rule(rules, hostname, service))
            .await
    }

    async fn remove_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        hostname: &str,
    ) -> Result<(), DomainError> {
        self.edit_ingress(token, tunnel, |rules| without_rule(rules, hostname))
            .await
    }

    async fn find_record(
        &self,
        token: &ApiToken,
        zone_id: &str,
        name: &str,
    ) -> Result<Option<DnsRecord>, DomainError> {
        let req = self
            .http
            .get(format!("{}/zones/{zone_id}/dns_records", self.api))
            .query(&[("name", name)]);
        let rows: Vec<RecordRow> = self.call(req, token).await?;
        Ok(rows.into_iter().next().map(|r| DnsRecord {
            id: r.id,
            kind: r.kind,
            content: r.content,
        }))
    }

    async fn create_cname(
        &self,
        token: &ApiToken,
        zone_id: &str,
        name: &str,
        target: &str,
    ) -> Result<String, DomainError> {
        let req = self
            .http
            .post(format!("{}/zones/{zone_id}/dns_records", self.api))
            .json(&json!({
                "type": "CNAME",
                "name": name,
                "content": target,
                "proxied": true,
                "ttl": 1,
                "comment": "LarOS tunnel publication",
            }));
        let created: Created = self.call(req, token).await?;
        Ok(created.id)
    }

    async fn delete_record(
        &self,
        token: &ApiToken,
        zone_id: &str,
        record_id: &str,
    ) -> Result<(), DomainError> {
        let req = self
            .http
            .delete(format!("{}/zones/{zone_id}/dns_records/{record_id}", self.api));
        match self.call::<Value>(req, token).await {
            Ok(_) => Ok(()),
            // Already gone (deleted by hand in the dashboard): nothing to do.
            Err(DomainError::External { reason, .. })
                if reason.to_ascii_lowercase().contains("not found") =>
            {
                Ok(())
            }
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::sync::{Arc, Mutex as StdMutex};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    #[test]
    fn rules_keep_the_catch_all_last() {
        let rules = with_rule(Vec::new(), "a.example.com", "http://127.0.0.1:3000");
        assert_eq!(
            rules,
            vec![
                json!({"hostname": "a.example.com", "service": "http://127.0.0.1:3000"}),
                json!({"service": CATCH_ALL}),
            ]
        );
        let custom =
            json!({"hostname": "ssh.example.com", "service": "ssh://localhost:22", "originRequest": {}});
        let rules = with_rule(
            vec![custom.clone(), json!({"service": "http_status:503"})],
            "b.example.com",
            "http://127.0.0.1:3000",
        );
        assert_eq!(hostname_of(&rules[0]), Some("b.example.com"));
        assert_eq!(rules[1], custom);
        assert_eq!(rules[2], json!({"service": "http_status:503"}));
        assert_eq!(rules.len(), 3);

        let replaced = with_rule(rules, "B.example.com", "http://127.0.0.1:4000");
        assert_eq!(replaced.len(), 3);
        let removed = without_rule(replaced, "b.example.com");
        assert_eq!(removed, vec![custom, json!({"service": "http_status:503"})]);
    }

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
                let auth = format!("authorization: Bearer {}", token().expose());
                assert!(request.0.lines().any(|line| line.eq_ignore_ascii_case(&auth)));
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
                r#"{"success":true,"result":[{"id":"r9","type":"A","content":"203.0.113.9"}]}"#,
            ),
            (200, r#"{"success":true,"result":{"id":"r10"}}"#),
            (
                200,
                r#"{"success":true,"result":{"id":"t","connections":[{},{}]}}"#,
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
        assert_eq!(api.connections(&token(), &tunnel()).await.unwrap(), 2);
        api.delete_record(&token(), "z1", "gone").await.unwrap();
        let seen = seen.lock().unwrap();
        assert_eq!(seen[0], "GET /zones?per_page=50");
        assert_eq!(seen[1], "GET /zones/z1/dns_records?name=a.example.com");
        assert!(seen[2].starts_with("POST /zones/z1/dns_records {"));
        assert!(seen[2].contains(r#""proxied":true"#));
        assert_eq!(seen[4], "DELETE /zones/z1/dns_records/gone");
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
}
