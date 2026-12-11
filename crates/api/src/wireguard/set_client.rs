use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::wireguard::WgClientId;
use serde::Deserialize;
use ts_rs::TS;

use super::WireguardState;
use crate::error::ApiError;

/// Body of `PATCH /api/v1/wireguard/clients/{id}`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct WireguardClientSwitchRequest {
    pub enabled: bool,
}

/// `PATCH /api/v1/wireguard/clients/{id}`: turns the device off or on.
pub async fn handle(
    State(state): State<WireguardState>,
    Path(id): Path<i64>,
    body: Result<Json<WireguardClientSwitchRequest>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Json(r) = body?;
    state.set_client.execute(WgClientId(id), r.enabled).await?;
    Ok(StatusCode::NO_CONTENT)
}
