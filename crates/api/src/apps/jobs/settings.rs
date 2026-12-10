use axum::Json;
use axum::extract::{Path, State};
use lar_domain::apps::AppId;

use super::AppJobsState;
use super::settings_dto::AppSettingsDto;
use crate::error::ApiError;

/// `GET /api/v1/apps/{id}/settings`: the app's settings and the folders it mounts.
pub async fn handle(
    State(state): State<AppJobsState>,
    Path(id): Path<String>,
) -> Result<Json<AppSettingsDto>, ApiError> {
    Ok(Json(state.settings.execute(&AppId::parse(&id)?).await?.into()))
}
