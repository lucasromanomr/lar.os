//! Cloudflare API adapter for publishing: zones, the tunnel's remotely managed
//! ingress rules, and the `CNAME` records pointing at the tunnel.

use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{
    DnsRecord, IngressRule, IngressSnapshot, NewIngress, TunnelApi, TunnelToken, Zone,
};
use lar_domain::gateway::Hostname;
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::Mutex;

mod adoption;
mod configuration;
mod setup_dns;
mod setup_ingress;
mod transport;

use super::ingress_rules::{add_specific, hostname_of, remove_specific, remove_wildcard};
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

#[async_trait]
impl TunnelApi for CloudflareTunnelApi {
    async fn zones(&self, token: &ApiToken) -> Result<Vec<Zone>, DomainError> {
        let rows: Vec<ZoneRow> = self.call(self.zone_request(), token).await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn setup_zones(&self, token: &ApiToken) -> Result<Vec<Zone>, DomainError> {
        let rows: Vec<ZoneRow> = self.list(|| self.zone_request(), token).await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn check_tunnel(&self, token: &ApiToken, tunnel: &TunnelToken) -> Result<(), DomainError> {
        self.config(token, tunnel).await.map(drop).map_err(|error| {
            if error.code() == Some("cloudflare_token_permission") {
                DomainError::Invalid(error.to_string())
            } else {
                error
            }
        })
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

    async fn plan_app_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        name: Option<&Hostname>,
        wildcard: &str,
        service: &str,
    ) -> Result<Option<NewIngress>, DomainError> {
        setup_ingress::plan(&self.config(token, tunnel).await?, name, wildcard, service)
    }

    async fn create_app_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        edit: &NewIngress,
    ) -> Result<(), DomainError> {
        self.apply_setup_ingress(token, tunnel, edit, false).await
    }

    async fn undo_app_ingress(
        &self,
        token: &ApiToken,
        tunnel: &TunnelToken,
        edit: &NewIngress,
    ) -> Result<(), DomainError> {
        self.apply_setup_ingress(token, tunnel, edit, true).await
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
        self.apply_setup_wildcard(token, tunnel, hostname, service).await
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
        Ok(rows.into_iter().find(|r| r.name == name).map(Into::into))
    }

    async fn records_at(
        &self,
        token: &ApiToken,
        zone_id: &str,
        name: &str,
    ) -> Result<Vec<DnsRecord>, DomainError> {
        Ok(self
            .record_rows(token, zone_id, name)
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    async fn create_cname(
        &self,
        token: &ApiToken,
        zone_id: &str,
        name: &str,
        target: &str,
    ) -> Result<String, DomainError> {
        self.post_cname(token, zone_id, name, target, "LarOS tunnel publication")
            .await
    }

    async fn create_setup_cname(
        &self,
        token: &ApiToken,
        zone_id: &str,
        name: &str,
        target: &str,
    ) -> Result<String, DomainError> {
        self.create_setup_record(token, zone_id, name, target, &setup_dns::new_comment()?)
            .await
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
