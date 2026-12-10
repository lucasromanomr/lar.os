use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::DomainError;

use super::PowerState;
use crate::error::ApiError;

/// `DELETE /api/v1/power/wol/devices/{id}`.
pub async fn handle(State(state): State<PowerState>, Path(id): Path<i64>) -> Result<StatusCode, ApiError> {
    let remove = state.remove_device;
    tokio::spawn(async move { remove.execute(id).await })
        .await
        .map_err(|e| DomainError::external("wake-on-lan device removal", e))??;
    Ok(StatusCode::NO_CONTENT)
}
