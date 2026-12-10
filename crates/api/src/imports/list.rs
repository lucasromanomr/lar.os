use axum::Json;
use axum::extract::State;

use super::{ImportJobDto, ImportsState};
use crate::error::ApiError;

/// `GET /api/v1/imports`: newest first, live progress for running jobs.
pub async fn handle(State(state): State<ImportsState>) -> Result<Json<Vec<ImportJobDto>>, ApiError> {
    let jobs = state.list.execute().await?;
    Ok(Json(jobs.into_iter().map(Into::into).collect()))
}
