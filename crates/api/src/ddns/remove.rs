//! `DELETE /api/v1/ddns`.

use axum::extract::State;
use axum::http::StatusCode;

use super::DdnsState;
use crate::error::ApiError;

/// Forgets the setting (204). The name at the provider stays as it is.
pub async fn delete(State(state): State<DdnsState>) -> Result<StatusCode, ApiError> {
    state.remove.execute().await?;
    Ok(StatusCode::NO_CONTENT)
}
