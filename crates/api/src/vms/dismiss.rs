use axum::extract::{Path, State};
use axum::http::StatusCode;

use super::{VmsState, name};
use crate::error::ApiError;

/// `DELETE /api/v1/vms/creations/{name}`: clears a failed creation from the list.
pub async fn handle(State(state): State<VmsState>, Path(raw): Path<String>) -> Result<StatusCode, ApiError> {
    state.dismiss.execute(&name(&raw)?)?;
    Ok(StatusCode::NO_CONTENT)
}
