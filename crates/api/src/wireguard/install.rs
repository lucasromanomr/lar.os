use axum::extract::State;
use axum::http::StatusCode;

use super::WireguardState;
use crate::error::ApiError;

/// `POST /api/v1/wireguard/install`: installs `wireguard-tools` and answers when done.
pub async fn handle(State(state): State<WireguardState>) -> Result<StatusCode, ApiError> {
    state.install.execute().await?;
    Ok(StatusCode::NO_CONTENT)
}
