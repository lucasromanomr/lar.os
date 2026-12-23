//! Cloudflare API adapter for publishing: zones, the tunnel's remotely managed
//! ingress rules, and the `CNAME` records pointing at the tunnel.

use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{DnsRecord, IngressRule, TunnelApi, TunnelToken, Zone};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Mutex;

mod configuration;

use super::ingress_rules::{add_specific, ensure_wildcard, hostname_of, remove_specific, remove_wildcard};
use configuration::rules_from;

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
            .map_err(|e| DomainError::external("cloudflare", e))?;
        let status = res.status();
        let body: Envelope<T> = res
            .json()
            .await
            .map_err(|e| DomainError::external("cloudflare", e))?;
        match body.result {
            Some(result) if body.success => Ok(result),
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
        Ok(u32::try_from(found.connections.len()).unwrap_or(u32::MAX))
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
            .map(|rule| {
                let service = rule
                    .get("service")
                    .and_then(Value::as_str)
                    .ok_or_else(|| DomainError::external("cloudflare", "ingress rule has no service"))?;
                Ok(IngressRule {
                    hostname: hostname_of(rule).map(str::to_owned),
                    service: service.to_owned(),
                })
            })
            .collect()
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
