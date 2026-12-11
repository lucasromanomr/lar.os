//! Small Tailscale actions without a body: start the service, turn off and back
//! on, sign out, forget the kept key.

use axum::extract::State;
use axum::http::StatusCode;

use super::TailscaleState;
use crate::error::ApiError;

/// `POST /api/v1/tailscale/service`: enable and start `tailscaled`.
pub async fn start_service(State(state): State<TailscaleState>) -> Result<StatusCode, ApiError> {
    state.start_service.execute().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/v1/tailscale/down`: turn off, staying signed in; the kept
/// options and key stay (409 `tailscale_needed_by_ssh` while SSH is tailnet-only).
pub async fn down(State(state): State<TailscaleState>) -> Result<StatusCode, ApiError> {
    state.disconnect.execute().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/v1/tailscale/logout`: sign the server out of the tailnet.
pub async fn logout(State(state): State<TailscaleState>) -> Result<StatusCode, ApiError> {
    state.logout.execute().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/v1/tailscale/resume`: turn back on with the kept options (and key).
pub async fn resume(State(state): State<TailscaleState>) -> Result<StatusCode, ApiError> {
    state.resume.execute().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /api/v1/tailscale/saved-key`: forget the kept auth key.
pub async fn forget_key(State(state): State<TailscaleState>) -> Result<StatusCode, ApiError> {
    state.forget_key.execute().await?;
    Ok(StatusCode::NO_CONTENT)
}
