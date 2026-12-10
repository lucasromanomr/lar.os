use axum::Json;
use axum::extract::{Path, State};

use super::{RemoteMountDto, RemoteMountsState, detached};
use crate::error::ApiError;

/// `POST /api/v1/remote-mounts/{id}/mount`. `409` when already mounted; a
/// failed attempt is a `200` whose `state` is `error` or `helperMissing`.
pub async fn handle(
    State(state): State<RemoteMountsState>,
    Path(id): Path<i64>,
) -> Result<Json<RemoteMountDto>, ApiError> {
    let view = detached(state.tasks.clone(), async move { state.mount.execute(id).await }).await?;
    Ok(Json(view.into()))
}
