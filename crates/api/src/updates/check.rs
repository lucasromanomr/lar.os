use axum::Json;
use axum::extract::State;

use super::{UpdateStatusDto, UpdatesState};
use crate::error::ApiError;

/// `POST /api/v1/updates/check`: asks GitHub now.
pub async fn handle(State(state): State<UpdatesState>) -> Result<Json<UpdateStatusDto>, ApiError> {
    Ok(Json(state.check.execute().await?.into()))
}
