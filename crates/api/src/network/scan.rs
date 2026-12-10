use axum::extract::State;
use axum::http::StatusCode;

use super::NetworkState;
use crate::error::ApiError;

/// `POST /api/v1/network/wifi/scan`: 202, results appear in the list a few seconds later.
pub async fn handle(State(state): State<NetworkState>) -> Result<StatusCode, ApiError> {
    state.scan.execute().await?;
    Ok(StatusCode::ACCEPTED)
}
