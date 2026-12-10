use axum::Json;
use axum::extract::{Path, State};

use super::{ChangeDto, NetworkState, detached};
use crate::error::ApiError;

/// `DELETE /api/v1/network/wifi/networks/{ssid}`.
pub async fn handle(
    State(state): State<NetworkState>,
    Path(ssid): Path<String>,
) -> Result<Json<ChangeDto>, ApiError> {
    let uc = state.forget;
    Ok(Json(detached(async move { uc.execute(&ssid).await }).await?))
}
