use axum::extract::{Path, State};
use axum::http::StatusCode;

use super::{NotificationsState, detached};
use crate::error::ApiError;

/// `POST /api/v1/notifications/channels/{id}/test`: `204` once sent;
/// `503 channel_test_failed` with the service's answer in `params.reason`.
pub async fn handle(
    State(state): State<NotificationsState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let test = state.test_channel;
    detached("channel test", async move { test.execute(id).await }).await?;
    Ok(StatusCode::NO_CONTENT)
}
