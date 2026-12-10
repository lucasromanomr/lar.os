use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::apps::AppId;

use super::AppJobsState;
use super::dto::JobTicketDto;
use crate::error::ApiError;

/// `DELETE /api/v1/apps/{id}/compose`: goes back to the file the app came with.
pub async fn handle(
    State(state): State<AppJobsState>,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<JobTicketDto>), ApiError> {
    let ticket = state.reset_compose.execute(&AppId::parse(&id)?).await?;
    Ok(JobTicketDto::accepted(ticket))
}
