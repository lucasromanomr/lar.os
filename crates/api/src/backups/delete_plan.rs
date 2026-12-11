use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::backups::PlanId;

use super::BackupsState;
use crate::error::ApiError;

/// `DELETE /api/v1/backups/plans/{id}`: `204`; the copies stay in the folder.
pub async fn handle(State(state): State<BackupsState>, Path(id): Path<i64>) -> Result<StatusCode, ApiError> {
    state.delete.execute(PlanId(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}
