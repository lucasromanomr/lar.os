use axum::Json;
use axum::extract::{Path, State};

use super::{AppStatusDto, AppsState};
use crate::error::ApiError;

/// `GET /api/v1/apps/{id}/status`: where the last install or update stands.
pub async fn handle(
    State(state): State<AppsState>,
    Path(id): Path<String>,
) -> Result<Json<AppStatusDto>, ApiError> {
    Ok(Json(state.status.execute(&id).await?.into()))
}
