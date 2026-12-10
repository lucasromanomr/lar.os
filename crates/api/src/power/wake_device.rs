use axum::extract::{Path, State};
use axum::http::StatusCode;

use super::PowerState;
use crate::error::ApiError;

/// `POST /api/v1/power/wol/devices/{id}/wake`: `204` once the packet is out.
/// Sending is one datagram, so a client disconnect cannot leave it half done.
pub async fn handle(State(state): State<PowerState>, Path(id): Path<i64>) -> Result<StatusCode, ApiError> {
    state.wake_device.execute(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
