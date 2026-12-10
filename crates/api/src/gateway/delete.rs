use axum::extract::{Path, State};
use axum::http::StatusCode;

use super::GatewayState;
use crate::error::ApiError;

/// `DELETE /api/v1/gateway/routes/{id}`.
pub async fn handle(State(state): State<GatewayState>, Path(id): Path<i64>) -> Result<StatusCode, ApiError> {
    state.delete.execute(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
