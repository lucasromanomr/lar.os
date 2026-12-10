use axum::extract::{Path, State};
use axum::http::StatusCode;

use super::ImportsState;
use crate::error::ApiError;

/// `POST /api/v1/imports/{id}/cancel`: `202`; the job stops after the current chunk.
pub async fn handle(State(state): State<ImportsState>, Path(id): Path<i64>) -> Result<StatusCode, ApiError> {
    state.cancel.execute(id).await?;
    Ok(StatusCode::ACCEPTED)
}
