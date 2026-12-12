//! POST /api/v1/apps/{id}/move-data/{uuid}

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use lar_domain::apps::AppId;

use super::{AppJobsState, JobTicketDto};
use crate::error::ApiError;

pub async fn handle(
    State(state): State<AppJobsState>,
    Path((id, uuid)): Path<(String, String)>,
) -> Result<(StatusCode, Json<JobTicketDto>), ApiError> {
    let ticket = state.move_data.execute(&AppId::parse(&id)?, uuid).await?;
    Ok(JobTicketDto::accepted(ticket))
}
