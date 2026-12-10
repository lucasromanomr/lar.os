use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::DomainError;

use super::DisksState;
use crate::error::ApiError;

/// `POST /api/v1/disks/{partition}/unmount`.
pub async fn handle(
    State(state): State<DisksState>,
    Path(name): Path<String>,
) -> Result<StatusCode, ApiError> {
    // Spawned so a client that hangs up cannot cancel an unmount halfway.
    tokio::spawn(async move { state.unmount.execute(&name).await })
        .await
        .map_err(|e| DomainError::external("unmount task", e))??;
    Ok(StatusCode::NO_CONTENT)
}
