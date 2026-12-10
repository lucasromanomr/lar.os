use axum::Json;
use axum::extract::State;

use super::{ChangeDto, NetworkState, detached};
use crate::error::ApiError;

/// `POST /api/v1/network/wifi/disconnect`.
pub async fn handle(State(state): State<NetworkState>) -> Result<Json<ChangeDto>, ApiError> {
    let uc = state.disconnect;
    Ok(Json(detached(async move { uc.execute().await }).await?))
}
