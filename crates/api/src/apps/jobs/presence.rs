use axum::Json;
use axum::extract::State;

use super::AppJobsState;
use crate::apps::presence_dto::PresenceOverviewDto;
use crate::error::ApiError;

/// `GET /api/v1/apps/presence`: what every app icon shows, ghosts included.
pub async fn handle(State(state): State<AppJobsState>) -> Result<Json<PresenceOverviewDto>, ApiError> {
    Ok(Json(state.presence.execute().await?.into()))
}
