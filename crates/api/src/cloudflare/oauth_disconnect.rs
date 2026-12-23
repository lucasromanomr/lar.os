//! Forgets the grant independently of the running connector.

use axum::extract::State;
use axum::http::StatusCode;

use super::CloudflareState;
use crate::error::ApiError;

/// `DELETE /oauth`. The credential worker finishes revocation if the browser leaves.
pub(super) async fn handle(State(state): State<CloudflareState>) -> Result<StatusCode, ApiError> {
    state.oauth.credentials.disconnect().await?;
    Ok(StatusCode::NO_CONTENT)
}
