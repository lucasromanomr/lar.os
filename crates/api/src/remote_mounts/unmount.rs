use axum::Json;
use axum::extract::{Path, Query, State};

use super::{ForceQuery, RemoteMountDto, RemoteMountsState, detached};
use crate::error::ApiError;

/// `POST /api/v1/remote-mounts/{id}/unmount[?force=true]`. `409` when not
/// mounted, or when busy (or the server is gone) without `force`.
pub async fn handle(
    State(state): State<RemoteMountsState>,
    Path(id): Path<i64>,
    Query(q): Query<ForceQuery>,
) -> Result<Json<RemoteMountDto>, ApiError> {
    let view = detached(state.tasks.clone(), async move {
        state.unmount.execute(id, q.force).await
    })
    .await?;
    Ok(Json(view.into()))
}
