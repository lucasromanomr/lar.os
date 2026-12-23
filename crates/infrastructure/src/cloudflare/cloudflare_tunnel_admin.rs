//! Tunnel administration endpoints for discovery, provisioning and removal.

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{AccountTunnel, AccountZone, TunnelAccount, TunnelAdmin, TunnelToken};
use reqwest::{Method, StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};

use super::tunnel_admin_http::{CloudflareTunnelAdmin, Failure, token_refused};

#[async_trait]
impl TunnelAdmin for CloudflareTunnelAdmin {
    async fn zones(&self, token: &ApiToken, account: Option<&str>) -> Result<Vec<AccountZone>, DomainError> {
        let url = format!("{}/zones", self.endpoint);
        let zones: Vec<Zone> = self
            .pages(token, || {
                let request = self.http.get(&url);
                match account {
                    Some(id) => request.query(&[("account.id", id)]),
                    None => request,
                }
            })
            .await
            .map_err(|error| error.mapped(token_refused))?;
        Ok(zones.into_iter().map(Zone::into_domain).collect())
    }

    async fn accounts(&self, token: &ApiToken) -> Result<Vec<TunnelAccount>, DomainError> {
        let rows: Vec<Account> = self
            .pages(token, || self.http.get(format!("{}/accounts", self.endpoint)))
            .await
            .map_err(|error| error.mapped(token_refused))?;
        Ok(rows.into_iter().map(Account::into_domain).collect())
    }

    async fn check_dns(&self, token: &ApiToken, zone: &str) -> Result<(), DomainError> {
        let url = format!("{}/zones/{}/dns_records", self.endpoint, path_id(zone)?);
        self.read::<Vec<Value>>(token, self.http.get(url).query(&[("per_page", 1)]))
            .await
            .map(drop)
            .map_err(|error| {
                error.mapped(|| {
                    DomainError::forbidden_rule(
                        "cloudflare_dns_permission",
                        "the Cloudflare token cannot read DNS records",
                    )
                })
            })
    }

    async fn check_tunnel(&self, token: &ApiToken, account: &str, tunnel: &str) -> Result<(), DomainError> {
        let url = self.tunnel_url(account, tunnel)?;
        match self.read::<TunnelDetails>(token, self.http.get(url)).await {
            Ok(details) if details.deleted_at.is_none() && details.id == tunnel => Ok(()),
            Ok(_) | Err(Failure::Http(StatusCode::NOT_FOUND)) => Err(unreadable()),
            Err(error) => Err(error.mapped(unreadable)),
        }
    }

    async fn tunnels(&self, token: &ApiToken, account: &str) -> Result<Vec<AccountTunnel>, DomainError> {
        let url = self.tunnels_url(account)?;
        let rows: Vec<Tunnel> = self
            .pages(token, || self.http.get(&url).query(&[("is_deleted", false)]))
            .await
            .map_err(|error| error.mapped(tunnel_permission))?;
        Ok(rows.into_iter().map(Tunnel::into_domain).collect())
    }

    async fn ingress(
        &self,
        token: &ApiToken,
        account: &str,
        tunnel: &str,
    ) -> Result<Vec<(String, String)>, DomainError> {
        let url = format!("{}/configurations", self.tunnel_url(account, tunnel)?);
        let result: ConfigResponse = match self.read(token, self.http.get(url)).await {
            Ok(result) => result,
            Err(Failure::Http(StatusCode::NOT_FOUND)) => return Ok(Vec::new()),
            Err(error) => return Err(error.mapped(tunnel_permission)),
        };
        Ok(result
            .config
            .and_then(|config| config.ingress)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|rule| Some((rule.hostname?, rule.service?)))
            .collect())
    }

    async fn create(
        &self,
        token: &ApiToken,
        account: &str,
        name: &str,
    ) -> Result<Option<String>, DomainError> {
        let request = self
            .http
            .post(self.tunnels_url(account)?)
            .json(&json!({ "name": name, "config_src": "cloudflare" }));
        match self.read::<TunnelDetails>(token, request).await {
            Ok(tunnel) => Ok(Some(tunnel.id)),
            Err(Failure::Http(StatusCode::CONFLICT) | Failure::NameTaken) => Ok(None),
            Err(error) => Err(error.mapped(tunnel_permission)),
        }
    }

    async fn connector_token(
        &self,
        token: &ApiToken,
        account: &str,
        tunnel: &str,
    ) -> Result<TunnelToken, DomainError> {
        let url = format!("{}/token", self.tunnel_url(account, tunnel)?);
        let raw: String = self
            .read(token, self.http.get(url))
            .await
            .map_err(|error| error.mapped(tunnel_permission))?;
        TunnelToken::parse(&raw).map_err(|_| DomainError::external("cloudflare", "invalid connector token"))
    }

    async fn clean_connections(
        &self,
        token: &ApiToken,
        account: &str,
        tunnel: &str,
    ) -> Result<(), DomainError> {
        self.remove(
            token,
            format!("{}/connections", self.tunnel_url(account, tunnel)?),
        )
        .await
    }

    async fn delete(&self, token: &ApiToken, account: &str, tunnel: &str) -> Result<(), DomainError> {
        self.remove(token, self.tunnel_url(account, tunnel)?).await
    }
}

impl CloudflareTunnelAdmin {
    fn tunnels_url(&self, account: &str) -> Result<String, DomainError> {
        Ok(format!(
            "{}/accounts/{}/cfd_tunnel",
            self.endpoint,
            path_id(account)?
        ))
    }

    fn tunnel_url(&self, account: &str, tunnel: &str) -> Result<String, DomainError> {
        Ok(format!("{}/{}", self.tunnels_url(account)?, path_id(tunnel)?))
    }

    async fn remove(&self, token: &ApiToken, url: String) -> Result<(), DomainError> {
        match self
            .call::<Value>(token, self.http.request(Method::DELETE, url))
            .await
        {
            Ok(_) | Err(Failure::Http(StatusCode::NOT_FOUND)) => Ok(()),
            Err(error) => Err(error.mapped(tunnel_permission)),
        }
    }
}

fn path_id(id: &str) -> Result<&str, DomainError> {
    if !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        Ok(id)
    } else {
        Err(DomainError::external("cloudflare", "invalid resource identifier"))
    }
}

fn unreadable() -> DomainError {
    DomainError::forbidden_rule(
        "cloudflare_tunnel_unreadable",
        "the Cloudflare token cannot read the saved tunnel",
    )
}

fn tunnel_permission() -> DomainError {
    DomainError::forbidden_rule(
        "cloudflare_tunnel_permission",
        "the Cloudflare token lacks tunnel permissions",
    )
}

#[derive(Deserialize)]
struct Account {
    id: String,
    name: String,
}

impl Account {
    fn into_domain(self) -> TunnelAccount {
        TunnelAccount {
            id: self.id,
            name: self.name,
        }
    }
}

#[derive(Deserialize)]
struct Zone {
    id: String,
    status: String,
    account: Option<Account>,
}

impl Zone {
    fn into_domain(self) -> AccountZone {
        AccountZone {
            id: self.id,
            active: self.status == "active",
            account: self.account.map(Account::into_domain),
        }
    }
}

#[derive(Deserialize)]
struct TunnelDetails {
    id: String,
    deleted_at: Option<String>,
}

#[derive(Deserialize)]
struct Tunnel {
    id: String,
    name: String,
    config_src: Option<String>,
    remote_config: Option<bool>,
    connections: Option<Vec<Value>>,
    status: Option<String>,
}

impl Tunnel {
    fn into_domain(self) -> AccountTunnel {
        let managed_locally = self
            .config_src
            .as_deref()
            .map_or(self.remote_config == Some(false), |src| src == "local");
        let connector_running = self
            .connections
            .is_some_and(|connections| !connections.is_empty())
            || matches!(self.status.as_deref(), Some("healthy" | "degraded"));
        AccountTunnel {
            id: self.id,
            name: self.name,
            managed_locally,
            connector_running,
        }
    }
}

#[derive(Deserialize)]
struct ConfigResponse {
    config: Option<Config>,
}

#[derive(Deserialize)]
struct Config {
    ingress: Option<Vec<IngressRule>>,
}

#[derive(Deserialize)]
struct IngressRule {
    hostname: Option<String>,
    service: Option<String>,
}
