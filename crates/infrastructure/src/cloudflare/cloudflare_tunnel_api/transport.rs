//! Cloudflare HTTP paths and response envelope handling.

use std::collections::BTreeSet;

use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::TunnelToken;
use serde::Deserialize;

use super::CloudflareTunnelApi;

impl CloudflareTunnelApi {
    /// Sends the request and unwraps Cloudflare's `{success, result, errors}` envelope.
    pub(super) async fn call<T: for<'de> Deserialize<'de>>(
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

    pub(super) fn tunnel_url(&self, tunnel: &TunnelToken) -> String {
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
pub(super) struct Tunnel {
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
    pub(super) fn connection_count(&self) -> u32 {
        u32::try_from(self.connections.len()).unwrap_or(u32::MAX)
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
