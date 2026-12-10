use axum::extract::{Path, State};
use axum::http::StatusCode;

use super::LinksState;
use crate::error::ApiError;

/// `DELETE /api/v1/links/{id}`: `204`, or `404` for an unknown link.
pub async fn handle(State(state): State<LinksState>, Path(id): Path<i64>) -> Result<StatusCode, ApiError> {
    state.remove.execute(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
