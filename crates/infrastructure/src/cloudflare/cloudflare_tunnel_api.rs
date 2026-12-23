//! Cloudflare API adapter for publishing: zones, the tunnel's remotely managed
//! ingress rules, and the `CNAME` records pointing at the tunnel.

use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{DnsRecord, IngressRule, IngressSnapshot, TunnelApi, TunnelToken, Zone};
use lar_domain::gateway::Hostname;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Mutex;

mod adoption;
mod configuration;
mod transport;

use super::ingress_rules::{add_specific, ensure_wildcard, hostname_of, remove_specific, remove_wildcard};
use configuration::rules_from;
use transport::Tunnel;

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
            .user_agent("lar")
            .build()
            .map_err(|e| DomainError::external("http client", e))?;
        Ok(Self {
            http,
            api: api.trim_end_matches('/').to_owned(),
            ingress_lock: Mutex::new(()),
        })
    }
}

#[derive(Deserialize)]
struct ZoneRow {
    id: String,
    name: String,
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
}

#[derive(Deserialize)]
struct Created {
    id: String,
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
        Ok(found.connection_count())
    }

    async fn connected_clients(&self, token: &ApiToken, tunnel: &TunnelToken) -> Result<usize, DomainError> {
        let found: Tunnel = self.call(self.http.get(self.tunnel_url(tunnel)), token).await?;
        found.connected_clients()
    }

    async fn add_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        hostname: &str,
        service: &str,
    ) -> Result<(), DomainError> {
        self.edit_ingress(token, tunnel, |_, rules| {
            add_specific(rules, hostname, service);
            Ok(true)
        })
        .await
        .map(drop)
    }

    async fn remove_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        hostname: &str,
    ) -> Result<(), DomainError> {
        self.edit_ingress(token, tunnel, |_, rules| {
            let before = rules.len();
            remove_specific(rules, hostname);
            Ok(rules.len() != before)
        })
        .await
        .map(drop)
    }

    async fn ingress(&self, token: &ApiToken, tunnel: &TunnelToken) -> Result<Vec<IngressRule>, DomainError> {
        let config = self.config(token, tunnel).await?;
        rules_from(&config)?
            .iter()
            .enumerate()
            .map(|(position, rule)| {
                let service = rule
                    .get("service")
                    .and_then(Value::as_str)
                    .ok_or_else(|| DomainError::external("cloudflare", "ingress rule has no service"))?;
                Ok(IngressRule {
                    hostname: hostname_of(rule).map(str::to_owned),
                    service: service.to_owned(),
                    rewrites_host: adoption::rewrites_host(&config, rule),
                    snapshot: IngressSnapshot {
                        position,
                        original: rule.to_string(),
                    },
                })
            })
            .collect()
    }

    async fn adopt_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        host: &Hostname,
        snapshot: &IngressSnapshot,
        loopback: &str,
    ) -> Result<(), DomainError> {
        self.edit_ingress(token, tunnel, |config, rules| {
            adoption::replace(config, rules, host, snapshot, loopback)
        })
        .await
        .map(drop)
    }

    async fn restore_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        snapshot: &IngressSnapshot,
        loopback: &str,
    ) -> Result<(), DomainError> {
        self.edit_ingress(token, tunnel, |_, rules| {
            adoption::restore(rules, snapshot, loopback)
        })
        .await
        .map(drop)
    }

    async fn ensure_wildcard_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        hostname: &str,
        service: &str,
    ) -> Result<bool, DomainError> {
        self.edit_ingress(token, tunnel, |config, rules| {
            if config
                .pointer("/originRequest/httpHostHeader")
                .and_then(Value::as_str)
                .is_some_and(|host| !host.is_empty())
            {
                return Err(DomainError::conflict(
                    "app_addresses_ingress_host_override",
                    "the tunnel overrides the origin host header",
                ));
            }
            ensure_wildcard(rules, hostname, service)
        })
        .await
    }

    async fn remove_wildcard_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        hostname: &str,
        service: &str,
    ) -> Result<bool, DomainError> {
        self.edit_ingress(token, tunnel, |_, rules| {
            Ok(remove_wildcard(rules, hostname, service))
        })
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
        Ok(rows.into_iter().find(|r| r.name == name).map(|r| DnsRecord {
            id: r.id,
            kind: r.kind,
            content: r.content,
            proxied: r.proxied,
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
mod tests;
