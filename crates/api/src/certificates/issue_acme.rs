//! Starts a Let's Encrypt issuance in the background.

use axum::extract::State;
use axum::http::StatusCode;

use super::CertificatesState;
use crate::error::ApiError;

/// `POST /api/v1/certificates/acme/issue`: start getting the Let's Encrypt
/// certificate. Answers 202 right away; the UI follows progress through the
/// certificate list (`pending`, then `active` or `failed` with the reason).
pub async fn handle(State(state): State<CertificatesState>) -> Result<StatusCode, ApiError> {
    state.issue_acme.prepare().await?;
    let issue = state.issue_acme.clone();
    tokio::spawn(async move {
        // The outcome is recorded on the certificate; this log is for the operator.
        if let Err(e) = issue.execute().await {
            tracing::warn!(error = %e, "let's encrypt issuance failed");
        }
    });
    Ok(StatusCode::ACCEPTED)
}
