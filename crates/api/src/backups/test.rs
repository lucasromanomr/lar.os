use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::backups::PlanId;

use super::{BackupsState, detached};
use crate::error::ApiError;

/// `POST /api/v1/backups/plans/{id}/test`: `202` once the restore test starts.
pub async fn handle(State(state): State<BackupsState>, Path(id): Path<i64>) -> Result<StatusCode, ApiError> {
    let test = state.test;
    detached(
        "restore test start",
        async move { test.execute(PlanId(id)).await },
    )
    .await?;
    Ok(StatusCode::ACCEPTED)
}
