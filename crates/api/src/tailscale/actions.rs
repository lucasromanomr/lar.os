//! Small Tailscale actions without a body: start the service, disconnect, sign out.

use axum::extract::State;
use axum::http::StatusCode;

use super::TailscaleState;
use crate::error::ApiError;

/// `POST /api/v1/tailscale/service`: enable and start `tailscaled`.
pub async fn start_service(State(state): State<TailscaleState>) -> Result<StatusCode, ApiError> {
    state.start_service.execute().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/v1/tailscale/down`: disconnect, staying signed in.
pub async fn down(State(state): State<TailscaleState>) -> Result<StatusCode, ApiError> {
    state.disconnect.execute().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/v1/tailscale/logout`: sign the server out of the tailnet.
pub async fn logout(State(state): State<TailscaleState>) -> Result<StatusCode, ApiError> {
    state.logout.execute().await?;
    Ok(StatusCode::NO_CONTENT)
}
