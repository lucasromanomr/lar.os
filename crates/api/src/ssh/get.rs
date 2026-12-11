use axum::Json;
use axum::extract::State;

use super::{SshAccessDto, SshState};
use crate::error::ApiError;

/// `GET /api/v1/ssh`.
pub async fn handle(State(state): State<SshState>) -> Result<Json<SshAccessDto>, ApiError> {
    Ok(Json(state.get.execute().await?.into()))
}
