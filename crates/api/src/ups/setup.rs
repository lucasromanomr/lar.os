//! `POST /api/v1/ups/setup`.

use axum::Json;
use axum::extract::State;

use super::{UpsDto, UpsState};
use crate::error::ApiError;

/// Installs NUT when needed and sets it up for the UPS on USB; answers with the screen's data.
/// Can take minutes the first time (package download).
pub async fn handle(State(state): State<UpsState>) -> Result<Json<UpsDto>, ApiError> {
    Ok(Json(state.set_up.execute().await?.into()))
}
