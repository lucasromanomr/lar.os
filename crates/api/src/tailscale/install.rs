//! `POST /install`: install Tailscale in the background.

use axum::extract::State;
use axum::http::StatusCode;

use super::TailscaleState;
use crate::error::ApiError;

/// `POST /api/v1/tailscale/install`: answers 202 right away; the UI follows
/// the status until it leaves `notInstalled`. 409 when installed or installing.
pub async fn handle(State(state): State<TailscaleState>) -> Result<StatusCode, ApiError> {
    state.install.prepare().await?;
    let install = state.install.clone();
    tokio::spawn(async move {
        if let Err(e) = install.execute().await {
            tracing::warn!(error = %e, "tailscale install failed");
        }
    });
    Ok(StatusCode::ACCEPTED)
}
