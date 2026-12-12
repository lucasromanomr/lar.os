//! GET /api/v1/apps/{id}/data-location

use axum::{
    Json,
    extract::{Path, State},
};
use lar_domain::apps::AppId;

use super::AppJobsState;
use crate::error::ApiError;

/// A path relative to Files, or null for the default location.
pub async fn handle(
    State(state): State<AppJobsState>,
    Path(id): Path<String>,
) -> Result<Json<Option<String>>, ApiError> {
    Ok(Json(state.move_data.location(&AppId::parse(&id)?).await?))
}
