use axum::Json;
use axum::extract::{Path, State};
use lar_domain::backups::PlanId;

use super::{BackupsState, RunDto};
use crate::error::ApiError;

/// `GET /api/v1/backups/plans/{id}/runs`: the last 50 runs, newest first.
pub async fn handle(
    State(state): State<BackupsState>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<RunDto>>, ApiError> {
    let runs = state.runs.execute(PlanId(id)).await?;
    Ok(Json(runs.into_iter().map(RunDto::from).collect()))
}
