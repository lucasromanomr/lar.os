use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::StatusCode;
use lar_application::wireguard::ClientView;
use serde::Deserialize;
use ts_rs::TS;

use super::{WireguardClientDto, WireguardState};
use crate::error::ApiError;

/// Body of `POST /api/v1/wireguard/clients`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct WireguardNewClientRequest {
    pub name: String,
}

/// `POST /api/v1/wireguard/clients`: 201 with the new device.
pub async fn handle(
    State(state): State<WireguardState>,
    body: Result<Json<WireguardNewClientRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<WireguardClientDto>), ApiError> {
    let Json(r) = body?;
    let client = state.create_client.execute(&r.name).await?;
    let view = ClientView { client, stats: None };
    Ok((StatusCode::CREATED, Json(view.into())))
}
