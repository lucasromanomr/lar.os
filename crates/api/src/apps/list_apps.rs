use axum::Json;
use axum::extract::State;

use super::{AppsState, InstalledAppDto};
use crate::error::ApiError;

/// `GET /api/v1/apps`: installed apps with state and usage. 503 without Docker.
pub async fn handle(State(state): State<AppsState>) -> Result<Json<Vec<InstalledAppDto>>, ApiError> {
    let apps = state.list.execute().await?;
    Ok(Json(apps.into_iter().map(Into::into).collect()))
}
