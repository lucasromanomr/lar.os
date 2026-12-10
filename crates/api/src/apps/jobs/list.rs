use axum::Json;
use axum::extract::State;

use super::AppJobsState;
use super::dto::JobDto;

/// `GET /api/v1/apps/jobs`: running and recent jobs, newest first.
pub async fn handle(State(state): State<AppJobsState>) -> Json<Vec<JobDto>> {
    Json(state.jobs.execute().into_iter().map(Into::into).collect())
}
