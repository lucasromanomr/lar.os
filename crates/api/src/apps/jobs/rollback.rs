use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::apps::AppId;

use super::AppJobsState;
use super::dto::JobTicketDto;
use crate::error::ApiError;

/// `POST /api/v1/apps/{id}/rollback`: starts going back to the version that
/// ran before the last update.
pub async fn handle(
    State(state): State<AppJobsState>,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<JobTicketDto>), ApiError> {
    let ticket = state.rollback.execute(&AppId::parse(&id)?).await?;
    Ok(JobTicketDto::accepted(ticket))
}
