//! Cloudflare adapter for DNS-01: creates and deletes TXT records and checks public DNS.

use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::certificates::{ApiToken, DnsProvider, DnsRecordRef};
use serde::Deserialize;
use serde_json::json;

const API: &str = "https://api.cloudflare.com/client/v4";
/// DNS over HTTPS on Cloudflare's public resolver, to see what the internet sees.
const DOH: &str = "https://cloudflare-dns.com/dns-query";
/// How long a new TXT record may take to become visible.
const WAIT_LIMIT: Duration = Duration::from_secs(120);
const WAIT_STEP: Duration = Duration::from_secs(5);

/// Cloudflare's DNS API with a scoped API token ("DNS: Edit" on the zone).
#[derive(Debug, Clone)]
pub struct CloudflareDns {
    http: reqwest::Client,
    api: String,
    doh: String,
}

impl CloudflareDns {
    pub fn new() -> Result<Self, DomainError> {
        Self::with_endpoints(API, DOH)
    }

    /// For tests: other API and DNS-over-HTTPS base URLs.
    pub fn with_endpoints(api: &str, doh: &str) -> Result<Self, DomainError> {
        super::install_crypto_provider();
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("lar")
            .build()
            .map_err(|e| DomainError::external("http client", e))?;
        Ok(Self {
            http,
            api: api.trim_end_matches('/').to_owned(),
            doh: doh.to_owned(),
        })
    }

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

    /// The zone holding `name`: tries `a.b.example.com`, `b.example.com`, `example.com`.
    async fn zone_for(&self, token: &ApiToken, name: &str) -> Result<String, DomainError> {
        for candidate in parents(name) {
            let req = self
                .http
                .get(format!("{}/zones", self.api))
                .query(&[("name", candidate)]);
            let zones: Vec<Zone> = self.call(req, token).await?;
            if let Some(zone) = zones.into_iter().next() {
                return Ok(zone.id);
            }
        }
        Err(DomainError::Invalid(format!(
            "the Cloudflare token cannot see a zone for {name}"
        )))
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
struct Zone {
    id: String,
}

#[derive(Deserialize)]
struct Record {
    id: String,
}

#[derive(Deserialize)]
struct Deleted {}

#[derive(Deserialize)]
struct DohAnswer {
    #[serde(rename = "Answer", default)]
    answer: Vec<DohRecord>,
}

#[derive(Deserialize)]
struct DohRecord {
    data: String,
}

/// `name` and each parent with at least two labels, longest first.
fn parents(name: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = name.trim_end_matches('.');
    while rest.matches('.').count() >= 1 {
        out.push(rest);
        match rest.split_once('.') {
            Some((_, parent)) => rest = parent,
            None => break,
        }
    }
    out
}

/// TXT data comes back quoted and possibly split into several quoted strings.
fn txt_matches(data: &str, value: &str) -> bool {
    let joined: String = data.split('"').skip(1).step_by(2).collect();
    joined == value || data == value
}

#[async_trait]
impl DnsProvider for CloudflareDns {
    async fn verify(&self, token: &ApiToken) -> Result<(), DomainError> {
        let req = self
            .http
            .get(format!("{}/zones", self.api))
            .query(&[("per_page", "5")]);
        let zones: Vec<Zone> = self.call(req, token).await?;
        if zones.is_empty() {
            return Err(DomainError::Invalid(
                "the Cloudflare token cannot see any zone".into(),
            ));
        }
        Ok(())
    }

    async fn create_txt(
        &self,
        token: &ApiToken,
        name: &str,
        value: &str,
    ) -> Result<DnsRecordRef, DomainError> {
        let zone_id = self.zone_for(token, name).await?;
        let req = self
            .http
            .post(format!("{}/zones/{zone_id}/dns_records", self.api))
            .json(&json!({ "type": "TXT", "name": name, "content": value, "ttl": 60, "comment": "LarOS ACME check" }));
        let record: Record = self.call(req, token).await?;
        Ok(DnsRecordRef {
            zone_id,
            record_id: record.id,
        })
    }

    async fn delete(&self, token: &ApiToken, record: &DnsRecordRef) -> Result<(), DomainError> {
        let req = self.http.delete(format!(
            "{}/zones/{}/dns_records/{}",
            self.api, record.zone_id, record.record_id
        ));
        let _: Deleted = self.call(req, token).await?;
        Ok(())
    }

    async fn wait_for_txt(&self, name: &str, value: &str) -> Result<(), DomainError> {
        let deadline = tokio::time::Instant::now() + WAIT_LIMIT;
        loop {
            let seen = self
                .http
                .get(&self.doh)
                .query(&[("name", name), ("type", "TXT")])
                .header("accept", "application/dns-json")
                .send()
                .await
                .ok()
                .map(|r| r.json::<DohAnswer>());
            if let Some(answer) = seen
                && let Ok(answer) = answer.await
                && answer.answer.iter().any(|r| txt_matches(&r.data, value))
            {
                return Ok(());
            }
            if tokio::time::Instant::now() >= deadline {
                return Err(DomainError::Unavailable(
                    "the DNS check record (still not visible after 2 minutes)",
                ));
            }
            tokio::time::sleep(WAIT_STEP).await;
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::sync::{Arc, Mutex};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    #[test]
    fn zone_candidates() {
        assert_eq!(
            parents("_acme-challenge.home.example.com"),
            [
                "_acme-challenge.home.example.com",
                "home.example.com",
                "example.com"
            ]
        );
    }

    #[test]
    fn txt_data_forms() {
        assert!(txt_matches("\"abc\"", "abc"));
        assert!(txt_matches("\"ab\" \"c\"", "abc"));
        assert!(!txt_matches("\"abd\"", "abc"));
    }

    /// Answers each request with the next canned JSON body and records "METHOD path".
    async fn fake_api(bodies: Vec<(u16, &'static str)>) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        tokio::spawn(async move {
            for (status, body) in bodies {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut buf = vec![0u8; 16 * 1024];
                let n = socket.read(&mut buf).await.unwrap();
                let head = String::from_utf8_lossy(&buf[..n]).to_string();
                let line = head.lines().next().unwrap_or_default().to_owned();
                let bearer = format!("authorization: Bearer {}", token().expose());
                let auth = head.lines().any(|line| line.eq_ignore_ascii_case(&bearer));
                log.lock()
                    .unwrap()
                    .push(format!("{} auth={auth}", line.rsplit_once(' ').unwrap().0));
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

    #[tokio::test]
    async fn creates_in_the_right_zone_and_deletes() {
        let (base, seen) = fake_api(vec![
            (200, r#"{"success":true,"result":[]}"#),
            (200, r#"{"success":true,"result":[{"id":"zone1"}]}"#),
            (200, r#"{"success":true,"result":{"id":"rec1"}}"#),
            (200, r#"{"success":true,"result":{"id":"rec1"}}"#),
        ])
        .await;
        let dns = CloudflareDns::with_endpoints(&base, &base).unwrap();
        let record = dns
            .create_txt(&token(), "_acme-challenge.home.example.com", "v")
            .await
            .unwrap();
        assert_eq!(
            record,
            DnsRecordRef {
                zone_id: "zone1".into(),
                record_id: "rec1".into()
            }
        );
        dns.delete(&token(), &record).await.unwrap();
        assert_eq!(
            *seen.lock().unwrap(),
            [
                "GET /zones?name=_acme-challenge.home.example.com auth=true",
                "GET /zones?name=home.example.com auth=true",
                "POST /zones/zone1/dns_records auth=true",
                "DELETE /zones/zone1/dns_records/rec1 auth=true",
            ]
        );
    }

    #[tokio::test]
    async fn refused_token_is_invalid() {
        let (base, _) = fake_api(vec![(
            403,
            r#"{"success":false,"errors":[{"message":"Invalid API Token"}],"result":null}"#,
        )])
        .await;
        let dns = CloudflareDns::with_endpoints(&base, &base).unwrap();
        let err = dns.verify(&token()).await.unwrap_err();
        assert!(matches!(err, DomainError::Invalid(m) if m.contains("Invalid API Token")));
    }

    #[tokio::test]
    async fn waits_until_resolvers_see_the_record() {
        let (base, _) = fake_api(vec![(200, r#"{"Answer":[{"data":"\"v\""}]}"#)]).await;
        let dns = CloudflareDns::with_endpoints(&base, &base).unwrap();
        dns.wait_for_txt("_acme-challenge.home.example.com", "v")
            .await
            .unwrap();
    }
}
