//! Sends the new address to DuckDNS, Cloudflare or a custom update link.

use std::net::IpAddr;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::ddns::{DdnsConfig, DdnsProvider, DdnsUpdater};
use reqwest::StatusCode;
use serde::Deserialize;
use serde_json::json;

const DUCKDNS: &str = "https://www.duckdns.org/update";
const CLOUDFLARE: &str = "https://api.cloudflare.com/client/v4";

/// Answers of the dyndns family that mean "your account or name is wrong", not "try later".
const REFUSALS: [&str; 6] = ["KO", "badauth", "nohost", "notfqdn", "abuse", "!donator"];

fn refused() -> DomainError {
    DomainError::invalid("ddns_refused", "the provider refused the name or the token")
}

/// The providers' HTTP APIs.
#[derive(Debug, Clone)]
pub struct HttpDdnsUpdater {
    http: reqwest::Client,
    duckdns: String,
    cloudflare: String,
}

impl HttpDdnsUpdater {
    pub fn new() -> Result<Self, DomainError> {
        Self::with_endpoints(DUCKDNS, CLOUDFLARE)
    }

    /// For tests: other DuckDNS and Cloudflare base URLs.
    pub fn with_endpoints(duckdns: &str, cloudflare: &str) -> Result<Self, DomainError> {
        Ok(Self {
            http: super::client()?,
            duckdns: duckdns.to_owned(),
            cloudflare: cloudflare.trim_end_matches('/').to_owned(),
        })
    }

    /// A GET whose 2xx text body says whether it worked.
    async fn plain(&self, req: reqwest::RequestBuilder) -> Result<(), DomainError> {
        let res = req
            .send()
            .await
            .map_err(|e| super::unreachable("ddns provider", e))?;
        let status = res.status();
        let body = res
            .text()
            .await
            .map_err(|e| super::unreachable("ddns provider", e))?;
        let first = body.split_whitespace().next().unwrap_or_default();
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN || REFUSALS.contains(&first)
        {
            return Err(refused());
        }
        if !status.is_success() {
            return Err(DomainError::external("ddns provider", status));
        }
        Ok(())
    }

    async fn duckdns(&self, c: &DdnsConfig, ip: IpAddr) -> Result<(), DomainError> {
        let ip = ip.to_string();
        let query = [
            ("domains", c.hostname.as_str()),
            ("token", c.secret.as_str()),
            ("ip", ip.as_str()),
        ];
        self.plain(self.http.get(&self.duckdns).query(&query)).await
    }

    async fn custom(&self, c: &DdnsConfig, ip: IpAddr) -> Result<(), DomainError> {
        let url = c.secret.replace("{ip}", &ip.to_string());
        self.plain(self.http.get(url)).await
    }

    async fn cf<T: for<'de> Deserialize<'de>>(
        &self,
        req: reqwest::RequestBuilder,
        token: &str,
    ) -> Result<T, DomainError> {
        let res = req
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| super::unreachable("cloudflare", e))?;
        let status = res.status();
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            return Err(refused());
        }
        let body: Envelope<T> = res
            .json()
            .await
            .map_err(|e| super::unreachable("cloudflare", e))?;
        match body.result {
            Some(r) if body.success => Ok(r),
            _ => Err(DomainError::external("cloudflare", status)),
        }
    }

    async fn cloudflare(&self, c: &DdnsConfig, ip: IpAddr) -> Result<(), DomainError> {
        let token = c.secret.as_str();
        let mut zone = None;
        for candidate in parents(&c.hostname) {
            let req = self
                .http
                .get(format!("{}/zones", self.cloudflare))
                .query(&[("name", candidate)]);
            let zones: Vec<Id> = self.cf(req, token).await?;
            if let Some(z) = zones.into_iter().next() {
                zone = Some(z.id);
                break;
            }
        }
        let zone =
            zone.ok_or_else(|| DomainError::invalid("ddns_zone_missing", "the token cannot see the zone"))?;
        let records = format!("{}/zones/{zone}/dns_records", self.cloudflare);
        let req = self
            .http
            .get(&records)
            .query(&[("type", "A"), ("name", c.hostname.as_str())]);
        let found: Vec<Id> = self.cf(req, token).await?;
        let body = json!({ "type": "A", "name": c.hostname, "content": ip.to_string(), "ttl": 1, "comment": "LarOS dynamic DNS" });
        let req = match found.first() {
            // Only the address changes: the proxy switch someone set by hand stays.
            Some(r) => self
                .http
                .patch(format!("{records}/{}", r.id))
                .json(&json!({ "content": ip.to_string() })),
            None => self.http.post(&records).json(&body),
        };
        let _: Id = self.cf(req, token).await?;
        Ok(())
    }
}

#[derive(Deserialize)]
struct Envelope<T> {
    success: bool,
    result: Option<T>,
}

#[derive(Deserialize)]
struct Id {
    id: String,
}

/// `name` and each parent with at least two labels, longest first.
fn parents(name: &str) -> Vec<&str> {
    let mut out = vec![name];
    let mut rest = name;
    while let Some((_, parent)) = rest.split_once('.') {
        if !parent.contains('.') {
            break;
        }
        out.push(parent);
        rest = parent;
    }
    out
}

#[async_trait]
impl DdnsUpdater for HttpDdnsUpdater {
    async fn update(&self, config: &DdnsConfig, ip: IpAddr) -> Result<(), DomainError> {
        match config.provider {
            DdnsProvider::DuckDns => self.duckdns(config, ip).await,
            DdnsProvider::Cloudflare => self.cloudflare(config, ip).await,
            DdnsProvider::Custom => self.custom(config, ip).await,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    #![allow(clippy::unwrap_used)]

    use std::sync::{Arc, Mutex};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    /// Answers each request with the next canned body and records "METHOD target".
    pub(crate) async fn fake_server(bodies: Vec<(u16, &'static str)>) -> (String, Arc<Mutex<Vec<String>>>) {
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
                let line = head.lines().next().unwrap_or_default();
                log.lock()
                    .unwrap()
                    .push(line.rsplit_once(' ').unwrap().0.to_owned());
                let reply = format!(
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(reply.as_bytes()).await.unwrap();
            }
        });
        (base, seen)
    }

    fn ip() -> IpAddr {
        "203.0.113.7".parse().unwrap()
    }

    #[test]
    fn zone_candidates() {
        assert_eq!(
            parents("a.home.example.com"),
            ["a.home.example.com", "home.example.com", "example.com"]
        );
        assert_eq!(parents("example.com"), ["example.com"]);
    }

    #[tokio::test]
    async fn duckdns_ok_and_ko() {
        let (base, seen) = fake_server(vec![(200, "OK"), (200, "KO")]).await;
        let up = HttpDdnsUpdater::with_endpoints(&format!("{base}/update"), &base).unwrap();
        let c = DdnsConfig::new(DdnsProvider::DuckDns, "casa", "tok", true).unwrap();
        up.update(&c, ip()).await.unwrap();
        assert_eq!(
            up.update(&c, ip()).await.unwrap_err().code(),
            Some("ddns_refused")
        );
        assert_eq!(
            seen.lock().unwrap()[0],
            "GET /update?domains=casa&token=tok&ip=203.0.113.7"
        );
    }

    #[tokio::test]
    async fn custom_link_gets_the_address() {
        let (base, seen) = fake_server(vec![(200, "good 203.0.113.7"), (500, "")]).await;
        let up = HttpDdnsUpdater::with_endpoints(&base, &base).unwrap();
        let mut c = DdnsConfig::new(DdnsProvider::Custom, "", "https://x.example/u?ip={ip}", true).unwrap();
        c.secret = format!("{base}/nic/update?myip={{ip}}");
        up.update(&c, ip()).await.unwrap();
        let err = up.update(&c, ip()).await.unwrap_err();
        assert!(!err.to_string().contains("nic/update"));
        assert_eq!(seen.lock().unwrap()[0], "GET /nic/update?myip=203.0.113.7");
    }

    #[tokio::test]
    async fn cloudflare_creates_then_patches() {
        let (base, seen) = fake_server(vec![
            (200, r#"{"success":true,"result":[]}"#),
            (200, r#"{"success":true,"result":[{"id":"z1"}]}"#),
            (200, r#"{"success":true,"result":[]}"#),
            (200, r#"{"success":true,"result":{"id":"r1"}}"#),
            (200, r#"{"success":true,"result":[{"id":"z1"}]}"#),
            (200, r#"{"success":true,"result":[{"id":"r1"}]}"#),
            (200, r#"{"success":true,"result":{"id":"r1"}}"#),
            (403, r#"{"success":false,"result":null}"#),
        ])
        .await;
        let up = HttpDdnsUpdater::with_endpoints(&base, &base).unwrap();
        let c = DdnsConfig::new(DdnsProvider::Cloudflare, "casa.example.com", "tok", true).unwrap();
        up.update(&c, ip()).await.unwrap();
        let apex = DdnsConfig {
            hostname: "example.com".into(),
            ..c.clone()
        };
        up.update(&apex, ip()).await.unwrap();
        assert_eq!(
            up.update(&c, ip()).await.unwrap_err().code(),
            Some("ddns_refused")
        );
        let seen = seen.lock().unwrap();
        assert_eq!(seen[3], "POST /zones/z1/dns_records");
        assert_eq!(seen[6], "PATCH /zones/z1/dns_records/r1");
    }
}
