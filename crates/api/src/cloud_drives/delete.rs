use axum::extract::{Path, Query, State};
use axum::http::StatusCode;

use super::{CloudDrivesState, ForceQuery, detached};
use crate::error::ApiError;

/// `DELETE /api/v1/cloud-drives/{id}[?force=true]`: unmounts, deletes the
/// token and the cache, then forgets the drive.
pub async fn handle(
    State(state): State<CloudDrivesState>,
    Path(id): Path<i64>,
    Query(q): Query<ForceQuery>,
) -> Result<StatusCode, ApiError> {
    detached(async move { state.delete.execute(id, q.force).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}
