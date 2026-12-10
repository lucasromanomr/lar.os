use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use ts_rs::TS;

use super::{ChangeDto, NetworkState, detached};
use crate::error::ApiError;

/// Body of `PUT /api/v1/network/primary`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SetPrimaryDto {
    /// Interface name, or `null` for automatic.
    pub interface: Option<String>,
}

/// `PUT /api/v1/network/primary`.
pub async fn handle(
    State(state): State<NetworkState>,
    Json(body): Json<SetPrimaryDto>,
) -> Result<Json<ChangeDto>, ApiError> {
    let uc = state.set_primary;
    Ok(Json(
        detached(async move { uc.execute(body.interface.as_deref()).await }).await?,
    ))
}
