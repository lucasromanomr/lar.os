use axum::Json;
use axum::extract::State;

use super::{BackupsDto, BackupsState};
use crate::error::ApiError;

/// `GET /api/v1/backups`: restic's presence, the plans with their last run, and the last restore.
pub async fn handle(State(state): State<BackupsState>) -> Result<Json<BackupsDto>, ApiError> {
    Ok(Json(state.get.execute().await?.into()))
}
