use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::shares::ShareId;

use super::{SharesState, run_detached};
use crate::error::ApiError;

/// `DELETE /api/v1/shares/{id}`: stops sharing; the folder stays.
pub async fn handle(State(state): State<SharesState>, Path(id): Path<i64>) -> Result<StatusCode, ApiError> {
    let delete = state.delete;
    run_detached(async move { delete.execute(ShareId(id)).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}
