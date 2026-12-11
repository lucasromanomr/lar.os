use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::backups::PlanId;

use super::{BackupsState, RunDto, detached};
use crate::error::ApiError;

/// `POST /api/v1/backups/plans/{id}/run`: `202` with the run as it starts.
pub async fn handle(
    State(state): State<BackupsState>,
    Path(id): Path<i64>,
) -> Result<(StatusCode, Json<RunDto>), ApiError> {
    let start = state.start;
    let run = detached("backup start", async move { start.execute(PlanId(id)).await }).await?;
    Ok((StatusCode::ACCEPTED, Json(run.into())))
}
