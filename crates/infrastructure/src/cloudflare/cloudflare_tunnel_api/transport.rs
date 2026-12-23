//! Cloudflare HTTP paths and response envelope handling.

use std::collections::BTreeSet;

use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{CloudflareDisplayName, TunnelDetails, TunnelToken};
use serde::Deserialize;

use super::CloudflareTunnelApi;

pub(super) enum MissingResource {
    Tunnel,
    DnsRecord,
}

impl MissingResource {
    fn error(&self) -> DomainError {
        DomainError::NotFound(match self {
            Self::Tunnel => "Cloudflare tunnel".into(),
            Self::DnsRecord => "Cloudflare DNS record".into(),
        })
    }

    fn matches(&self, errors: &[ApiMessage]) -> bool {
        // 81044 identifies a missing DNS record, not a missing tunnel or zone.
        matches!(self, Self::DnsRecord)
            && !errors.is_empty()
            && errors.iter().all(|error| error.code == Some(81044))
    }
}

impl CloudflareTunnelApi {
    /// Sends the request and unwraps Cloudflare's `{success, result, errors}` envelope.
    pub(super) async fn call<T: for<'de> Deserialize<'de>>(
        &self,
        req: reqwest::RequestBuilder,
        token: &ApiToken,
    ) -> Result<T, DomainError> {
        self.call_page(req, token, None).await.map(|(result, _)| result)
    }

    pub(super) async fn call_resource<T: for<'de> Deserialize<'de>>(
        &self,
        req: reqwest::RequestBuilder,
        token: &ApiToken,
        resource: MissingResource,
    ) -> Result<T, DomainError> {
        self.call_page(req, token, Some(resource))
            .await
            .map(|(result, _)| result)
    }

    pub(super) async fn list<T: for<'de> Deserialize<'de>>(
        &self,
        request: impl Fn() -> reqwest::RequestBuilder + Send,
        token: &ApiToken,
    ) -> Result<Vec<T>, DomainError> {
        let (mut rows, pages) = self.call_page::<Vec<T>>(request(), token, None).await?;
        for page in 2..=pages {
            let (mut next, _) = self
                .call_page(request().query(&[("page", page)]), token, None)
                .await?;
            rows.append(&mut next);
        }
        Ok(rows)
    }

    async fn call_page<T: for<'de> Deserialize<'de>>(
        &self,
        req: reqwest::RequestBuilder,
        token: &ApiToken,
        resource: Option<MissingResource>,
    ) -> Result<(T, u32), DomainError> {
        let res = req
            .bearer_auth(token.expose())
            .send()
            .await
            .map_err(|_| unreachable("API request failed"))?;
        let status = res.status();
        if status.is_server_error() {
            return Err(unreachable("API request failed"));
        }
        if matches!(status.as_u16(), 401 | 403) {
            return Err(permission_denied());
        }
        let body = res.json::<Envelope<T>>().await;
        if body
            .as_ref()
            .is_ok_and(|body| !body.success && body.errors.iter().any(|error| error.code == Some(10000)))
        {
            return Err(permission_denied());
        }
        if let Some(resource) = resource
            && (status == reqwest::StatusCode::NOT_FOUND
                || body
                    .as_ref()
                    .is_ok_and(|body| !body.success && resource.matches(&body.errors)))
        {
            return Err(resource.error());
        }
        let body = body.map_err(|_| {
            if status.is_success() {
                unreachable("invalid API response")
            } else {
                DomainError::external("cloudflare", "invalid API response")
            }
        })?;
        match body.result {
            Some(result) if status.is_success() && body.success => Ok((
                result,
                body.result_info.and_then(|info| info.total_pages).unwrap_or(1),
            )),
            _ => Err(DomainError::external("cloudflare", "API request was refused")),
        }
    }

    pub(super) fn tunnel_url(&self, tunnel: &TunnelToken) -> String {
        format!(
            "{}/accounts/{}/cfd_tunnel/{}",
            self.api,
            tunnel.account_id(),
            tunnel.tunnel_id()
        )
    }
}

fn permission_denied() -> DomainError {
    DomainError::invalid(
        "cloudflare_token_permission",
        "Cloudflare refused the token: Authentication error or insufficient permissions",
    )
}

fn unreachable(reason: &'static str) -> DomainError {
    DomainError::unavailable_rule("cloudflare_unreachable", reason)
}

#[derive(Deserialize)]
struct Envelope<T> {
    success: bool,
    result: Option<T>,
    result_info: Option<ResultInfo>,
    #[serde(default)]
    errors: Vec<ApiMessage>,
}

#[derive(Deserialize)]
struct ApiMessage {
    code: Option<u32>,
}

#[derive(Deserialize)]
struct ResultInfo {
    total_pages: Option<u32>,
}

#[derive(Deserialize)]
pub(super) struct Tunnel {
    name: Option<String>,
    #[serde(default)]
    connections: Vec<ConnectionRow>,
}

#[derive(Deserialize)]
struct ConnectionRow {
    client_id: Option<String>,
    #[serde(default)]
    is_pending_reconnect: bool,
}

impl Tunnel {
    pub(super) fn details(self) -> TunnelDetails {
        TunnelDetails {
            name: self.name.as_deref().and_then(CloudflareDisplayName::new),
            connections: u32::try_from(self.connections.len()).unwrap_or(u32::MAX),
        }
    }

    pub(super) fn connected_clients(self) -> Result<usize, DomainError> {
        let mut clients = BTreeSet::new();
        for connection in self.connections.into_iter().filter(|c| !c.is_pending_reconnect) {
            let id = connection
                .client_id
                .filter(|id| !id.trim().is_empty())
                .ok_or_else(|| {
                    DomainError::conflict(
                        "app_addresses_connector_identity_unavailable",
                        "Cloudflare did not identify every connected tunnel client",
                    )
                })?;
            clients.insert(id.to_ascii_lowercase());
        }
        Ok(clients.len())
    }
}
