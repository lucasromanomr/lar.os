//! `GET /settings`: what LarOS keeps for turning Tailscale back on.

use axum::Json;
use axum::extract::State;
use lar_application::tailscale::TailscaleSettings;
use serde::Serialize;
use ts_rs::TS;

use super::TailscaleState;
use crate::error::ApiError;

/// The kept options; the key itself never leaves the server, only `hasKey`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TailscaleSettingsDto {
    /// Kept by LarOS; `false` means read from the client (or the defaults).
    pub saved: bool,
    /// An auth key is kept, so signing in again needs no paste.
    pub has_key: bool,
    pub hostname: Option<String>,
    pub ssh: bool,
    pub exit_node: bool,
    pub advertise_lan: bool,
    /// SSH only takes sign-ins over the tailnet: Tailscale can't be turned off.
    pub ssh_needs_tailnet: bool,
}

impl From<TailscaleSettings> for TailscaleSettingsDto {
    fn from(s: TailscaleSettings) -> Self {
        Self {
            saved: s.saved,
            has_key: s.has_key,
            hostname: s.hostname.map(|h| h.as_str().to_owned()),
            ssh: s.ssh,
            exit_node: s.exit_node,
            advertise_lan: s.advertise_lan,
            ssh_needs_tailnet: s.ssh_needs_tailnet,
        }
    }
}

/// `GET /api/v1/tailscale/settings`.
pub async fn handle(State(state): State<TailscaleState>) -> Result<Json<TailscaleSettingsDto>, ApiError> {
    Ok(Json(state.settings.execute().await?.into()))
}
