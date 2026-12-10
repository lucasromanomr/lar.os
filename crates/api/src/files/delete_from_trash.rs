use axum::extract::{Path, State};
use axum::http::StatusCode;

use super::FilesState;
use crate::error::ApiError;

/// `DELETE /api/v1/files/trash/{id}`: gone for good.
pub async fn handle(State(state): State<FilesState>, Path(id): Path<i64>) -> Result<StatusCode, ApiError> {
    state.delete_from_trash.execute(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
