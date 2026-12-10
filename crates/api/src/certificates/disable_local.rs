use axum::extract::State;
use axum::http::StatusCode;

use super::CertificatesState;
use crate::error::ApiError;

/// `DELETE /api/v1/certificates/local`: stop local HTTPS and forget the authority.
pub async fn handle(State(state): State<CertificatesState>) -> Result<StatusCode, ApiError> {
    state.disable_local.execute().await?;
    Ok(StatusCode::NO_CONTENT)
}
