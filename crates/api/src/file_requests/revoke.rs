//! Revocation leaves the inbox intact.
use super::FileRequestsState;
use crate::error::ApiError;
use axum::{
    extract::{Path, State},
    http::StatusCode,
};

pub async fn handle(
    State(state): State<FileRequestsState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    state.revoke(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
