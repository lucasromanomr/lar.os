use axum::Json;
use axum::extract::{Path, State};

use super::{CloudDriveDto, CloudDrivesState, detached};
use crate::error::ApiError;

/// `POST /api/v1/cloud-drives/{id}/mount`. `409` when already mounted or not
/// connected; a failed attempt is a `200` whose `state` is `error` or `helperMissing`.
pub async fn handle(
    State(state): State<CloudDrivesState>,
    Path(id): Path<i64>,
) -> Result<Json<CloudDriveDto>, ApiError> {
    let view = detached(async move { state.mount.execute(id).await }).await?;
    Ok(Json(view.into()))
}
