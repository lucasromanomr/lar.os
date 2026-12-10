use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::apps::AppId;

use super::AppJobsState;
use super::compose::ComposeRequest;
use super::dto::JobTicketDto;
use crate::error::ApiError;

/// `PUT /api/v1/apps/{id}/compose`: saves an edited compose file and starts
/// the app from it; a failed start goes back to the previous file.
pub async fn handle(
    State(state): State<AppJobsState>,
    Path(id): Path<String>,
    Json(req): Json<ComposeRequest>,
) -> Result<(StatusCode, Json<JobTicketDto>), ApiError> {
    let ticket = state.edit_compose.execute(&AppId::parse(&id)?, &req.yaml).await?;
    Ok(JobTicketDto::accepted(ticket))
}
