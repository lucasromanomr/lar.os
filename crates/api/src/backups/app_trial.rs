//! One isolated app check. A disconnected client must not interrupt cleanup.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::backups::{PlanId, SnapshotId};

use super::{BackupsState, detached};
use crate::error::ApiError;

/// Returns 204 only after the application from the copy becomes healthy.
pub async fn handle(
    State(state): State<BackupsState>,
    Path((plan, id)): Path<(i64, String)>,
) -> Result<StatusCode, ApiError> {
    let snapshot = SnapshotId::parse(&id)?;
    detached("backup app check", async move {
        state.trial.execute(PlanId(plan), snapshot).await
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
