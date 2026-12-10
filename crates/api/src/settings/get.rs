use axum::Json;
use axum::extract::State;

use super::{SettingsDto, SettingsState};
use crate::error::ApiError;

/// `GET /api/v1/settings`.
pub async fn handle(State(state): State<SettingsState>) -> Result<Json<SettingsDto>, ApiError> {
    Ok(Json(state.get.execute().await?.into()))
}
