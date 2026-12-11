//! `GET /api/v1/ups`.

use axum::Json;
use axum::extract::State;

use super::{UpsDto, UpsState};
use crate::error::ApiError;

/// The UPS as NUT sees it, and the settings.
pub async fn handle(State(state): State<UpsState>) -> Result<Json<UpsDto>, ApiError> {
    Ok(Json(state.get.execute().await?.into()))
}
