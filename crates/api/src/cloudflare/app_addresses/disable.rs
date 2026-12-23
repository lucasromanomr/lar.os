//! Turn off automatic public app addresses.

use axum::extract::State;
use axum::http::StatusCode;

use super::AppAddressesState;
use crate::error::ApiError;

/// `DELETE /api/v1/cloudflare/app-addresses`.
pub(super) async fn handle(State(state): State<AppAddressesState>) -> Result<StatusCode, ApiError> {
    state.disable.execute(state.trial).await?;
    Ok(StatusCode::NO_CONTENT)
}
