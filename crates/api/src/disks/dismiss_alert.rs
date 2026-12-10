use axum::extract::{Path, State};
use axum::http::StatusCode;

use super::DisksState;
use crate::error::ApiError;

/// `POST /api/v1/disks/alerts/{id}/dismiss`.
pub async fn handle(State(state): State<DisksState>, Path(id): Path<i64>) -> Result<StatusCode, ApiError> {
    state.dismiss_alert.execute(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
