//! Cloudflare API adapter for publishing: zones, the tunnel's remotely managed
//! ingress rules, and the `CNAME` records pointing at the tunnel.

use std::time::Duration;

use lar_domain::DomainError;
use lar_domain::cloudflare::{DnsRecord, Zone};
use serde::Deserialize;
use tokio::sync::Mutex;

mod adoption;
mod configuration;
mod operations;
mod setup_dns;
mod setup_ingress;
mod transport;

const API: &str = "https://api.cloudflare.com/client/v4";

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

    fn zone_request(&self) -> reqwest::RequestBuilder {
        self.http
            .get(format!("{}/zones", self.api))
            .query(&[("per_page", "50")])
    }
}

#[derive(Deserialize)]
struct ZoneRow {
    id: String,
    name: String,
}

impl From<ZoneRow> for Zone {
    fn from(row: ZoneRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
        }
    }
}

#[derive(Deserialize)]
struct RecordRow {
    id: String,
    name: String,
    #[serde(default)]
    proxied: bool,
    #[serde(rename = "type")]
    kind: String,
    content: String,
    comment: Option<String>,
}

impl From<RecordRow> for DnsRecord {
    fn from(row: RecordRow) -> Self {
        Self {
            id: row.id,
            kind: row.kind,
            content: row.content,
            proxied: row.proxied,
        }
    }
}

#[derive(Deserialize)]
struct Created {
    id: String,
}

#[cfg(test)]
mod tests;
