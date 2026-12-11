use axum::Json;
use axum::extract::State;

use super::{WireguardState, WireguardStatusDto};
use crate::error::ApiError;

/// `GET /api/v1/wireguard`.
pub async fn handle(State(state): State<WireguardState>) -> Result<Json<WireguardStatusDto>, ApiError> {
    Ok(Json(state.get.execute().await?.into()))
}
