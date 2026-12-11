use axum::Json;
use axum::extract::{Path, State};
use lar_domain::backups::PlanId;

use super::{BackupsState, SnapshotDto};
use crate::error::ApiError;

/// `GET /api/v1/backups/plans/{id}/snapshots`: the copies, newest first.
pub async fn handle(
    State(state): State<BackupsState>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<SnapshotDto>>, ApiError> {
    let list = state.snapshots.execute(PlanId(id)).await?;
    Ok(Json(list.into_iter().map(SnapshotDto::from).collect()))
}
