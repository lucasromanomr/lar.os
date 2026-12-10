use axum::Json;
use axum::extract::{Path, State};

use super::{DiskHealthDto, DisksState};
use crate::error::ApiError;

/// `GET /api/v1/disks/{name}/health`: reads SMART now.
pub async fn handle(
    State(state): State<DisksState>,
    Path(name): Path<String>,
) -> Result<Json<DiskHealthDto>, ApiError> {
    Ok(Json(state.health.execute(&name).await?.into()))
}
