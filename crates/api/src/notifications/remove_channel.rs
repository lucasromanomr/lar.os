use axum::extract::{Path, State};
use axum::http::StatusCode;

use super::{NotificationsState, detached};
use crate::error::ApiError;

/// `DELETE /api/v1/notifications/channels/{id}`.
pub async fn handle(
    State(state): State<NotificationsState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let remove = state.remove_channel;
    detached("channel removal", async move { remove.execute(id).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}
