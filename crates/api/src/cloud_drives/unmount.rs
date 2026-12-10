use axum::Json;
use axum::extract::{Path, Query, State};

use super::{CloudDriveDto, CloudDrivesState, ForceQuery, detached};
use crate::error::ApiError;

/// `POST /api/v1/cloud-drives/{id}/unmount[?force=true]`. `409` when not
/// mounted, or busy without `force`.
pub async fn handle(
    State(state): State<CloudDrivesState>,
    Path(id): Path<i64>,
    Query(q): Query<ForceQuery>,
) -> Result<Json<CloudDriveDto>, ApiError> {
    let view = detached(async move { state.unmount.execute(id, q.force).await }).await?;
    Ok(Json(view.into()))
}
