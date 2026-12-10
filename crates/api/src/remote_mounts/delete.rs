use axum::extract::{Path, Query, State};
use axum::http::StatusCode;

use super::{ForceQuery, RemoteMountsState, detached};
use crate::error::ApiError;

/// `DELETE /api/v1/remote-mounts/{id}[?force=true]`: unmounts, then forgets it.
pub async fn handle(
    State(state): State<RemoteMountsState>,
    Path(id): Path<i64>,
    Query(q): Query<ForceQuery>,
) -> Result<StatusCode, ApiError> {
    detached(state.tasks.clone(), async move {
        state.delete.execute(id, q.force).await
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
