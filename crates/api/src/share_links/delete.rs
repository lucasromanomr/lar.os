use axum::extract::{Path, State};
use axum::http::StatusCode;

use super::ShareLinksState;
use crate::error::ApiError;

/// `DELETE /api/v1/share-links/{id}`: revoke at once.
pub async fn handle(
    State(state): State<ShareLinksState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    state.delete.execute(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
