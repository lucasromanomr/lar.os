use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use lar_application::wireguard::ServerInput;
use serde::Deserialize;
use ts_rs::TS;

use super::{WireguardState, WireguardStatusDto};
use crate::error::ApiError;

/// Body of `PUT /api/v1/wireguard`: the whole form.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct WireguardSettingsRequest {
    pub enabled: bool,
    /// Domain name or public IP devices dial.
    pub endpoint: String,
    pub port: u16,
    /// `10.14.0.0/24`.
    pub subnet: String,
    pub route_all: bool,
    /// Comma-separated DNS servers, may be empty.
    pub dns: String,
}

/// `PUT /api/v1/wireguard`: saves the settings, starts or stops the server
/// and answers the new state.
pub async fn handle(
    State(state): State<WireguardState>,
    body: Result<Json<WireguardSettingsRequest>, JsonRejection>,
) -> Result<Json<WireguardStatusDto>, ApiError> {
    let Json(r) = body?;
    state
        .configure
        .execute(ServerInput {
            enabled: r.enabled,
            endpoint: r.endpoint,
            port: r.port,
            subnet: r.subnet,
            route_all: r.route_all,
            dns: r.dns,
        })
        .await?;
    Ok(Json(state.get.execute().await?.into()))
}
