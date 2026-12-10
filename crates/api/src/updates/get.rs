use axum::Json;
use axum::extract::State;

use super::{UpdateStatusDto, UpdatesState};
use crate::error::ApiError;

/// `GET /api/v1/updates`.
pub async fn handle(State(state): State<UpdatesState>) -> Result<Json<UpdateStatusDto>, ApiError> {
    Ok(Json(state.status.execute().await?.into()))
}
