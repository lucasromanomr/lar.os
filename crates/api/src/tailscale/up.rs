//! `POST /up`: turn Tailscale on with the owner's options.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_domain::tailscale::{AuthKey, DeviceName, UpOptions};
use serde::Deserialize;
use ts_rs::TS;

use super::TailscaleState;
use crate::error::ApiError;

/// Body of `POST /up`. Every flag defaults to off. The key is kept on the
/// server only with `rememberKey`; without a key a kept one stays.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpRequest {
    #[ts(optional)]
    pub auth_key: Option<String>,
    #[ts(optional)]
    pub hostname: Option<String>,
    #[serde(default)]
    pub ssh: bool,
    #[serde(default)]
    pub exit_node: bool,
    #[serde(default)]
    pub advertise_lan: bool,
    /// Keep the typed key so Tailscale can sign in again later without a paste.
    #[serde(default)]
    pub remember_key: bool,
}

impl std::fmt::Debug for UpRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The auth key is a secret: never printed.
        f.debug_struct("UpRequest")
            .field("hostname", &self.hostname)
            .field("remember_key", &self.remember_key)
            .finish_non_exhaustive()
    }
}

/// `POST /api/v1/tailscale/up`: 204. Without a key, the sign-in link then
/// shows in `GET /status`.
pub async fn handle(
    State(state): State<TailscaleState>,
    Json(req): Json<UpRequest>,
) -> Result<StatusCode, ApiError> {
    let blank = |s: &Option<String>| s.as_deref().is_none_or(|s| s.trim().is_empty());
    let options = UpOptions {
        auth_key: if blank(&req.auth_key) {
            None
        } else {
            req.auth_key.as_deref().map(AuthKey::parse).transpose()?
        },
        hostname: if blank(&req.hostname) {
            None
        } else {
            req.hostname.as_deref().map(DeviceName::parse).transpose()?
        },
        ssh: req.ssh,
        exit_node: req.exit_node,
        advertise_lan: req.advertise_lan,
    };
    state.connect.execute(&options, req.remember_key).await?;
    Ok(StatusCode::NO_CONTENT)
}
