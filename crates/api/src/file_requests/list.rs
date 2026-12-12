//! Owner-only request management.
use super::{FileRequestDto, FileRequestsState};
use crate::error::ApiError;
use axum::{Json, extract::State};

pub async fn handle(State(state): State<FileRequestsState>) -> Result<Json<Vec<FileRequestDto>>, ApiError> {
    Ok(Json(state.list().await?.into_iter().map(Into::into).collect()))
}
