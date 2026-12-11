use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::wireguard::WgClientId;

use super::WireguardState;
use crate::error::ApiError;

/// `DELETE /api/v1/wireguard/clients/{id}`.
pub async fn handle(
    State(state): State<WireguardState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    state.delete_client.execute(WgClientId(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}
