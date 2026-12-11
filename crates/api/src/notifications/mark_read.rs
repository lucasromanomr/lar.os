use axum::extract::{Path, State};
use axum::http::StatusCode;

use super::{NotificationsState, detached};
use crate::error::ApiError;

/// `POST /api/v1/notifications/{id}/read`: `204`, or `404` when gone.
pub async fn one(
    State(state): State<NotificationsState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let mark = state.mark_read;
    detached("notification read", async move { mark.execute(Some(id)).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/v1/notifications/read`: marks every notification as read.
pub async fn all(State(state): State<NotificationsState>) -> Result<StatusCode, ApiError> {
    let mark = state.mark_read;
    detached("notifications read", async move { mark.execute(None).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}
