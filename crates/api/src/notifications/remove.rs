use axum::extract::{Path, State};
use axum::http::StatusCode;

use super::{NotificationsState, detached};
use crate::error::ApiError;

/// `DELETE /api/v1/notifications/{id}`: `204`, or `404` when gone.
pub async fn one(
    State(state): State<NotificationsState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let remove = state.remove;
    detached(
        "notification removal",
        async move { remove.execute(Some(id)).await },
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /api/v1/notifications`: clears the center.
pub async fn all(State(state): State<NotificationsState>) -> Result<StatusCode, ApiError> {
    let remove = state.remove;
    detached("notifications removal", async move { remove.execute(None).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}
