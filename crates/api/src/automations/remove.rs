use axum::extract::{Path, State};
use axum::http::StatusCode;

use super::AutomationsState;
use crate::error::ApiError;

/// `DELETE /api/v1/automations/{id}`.
pub async fn handle(
    State(state): State<AutomationsState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    state.remove.execute(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
