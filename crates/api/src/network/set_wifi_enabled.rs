use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use ts_rs::TS;

use super::{ChangeDto, NetworkState, detached};
use crate::error::ApiError;

/// Body of `PUT /api/v1/network/wifi/enabled`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WifiEnabledDto {
    pub enabled: bool,
}

/// `PUT /api/v1/network/wifi/enabled`.
pub async fn handle(
    State(state): State<NetworkState>,
    Json(body): Json<WifiEnabledDto>,
) -> Result<Json<ChangeDto>, ApiError> {
    let uc = state.set_wifi_enabled;
    Ok(Json(
        detached(async move { uc.execute(body.enabled).await }).await?,
    ))
}
