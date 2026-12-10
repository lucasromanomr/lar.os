use axum::Json;
use axum::extract::State;

use super::{DesktopLayoutDto, DesktopState};
use crate::error::ApiError;

/// `GET /api/v1/desktop/layout`: every placed icon.
pub async fn handle(State(state): State<DesktopState>) -> Result<Json<DesktopLayoutDto>, ApiError> {
    Ok(Json(state.get.execute().await?.into()))
}
