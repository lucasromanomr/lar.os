//! A guest sees the deadline and size limit only.
use super::{FileRequestsState, token};
use crate::error::ApiError;
use axum::{Json, extract::State, http::HeaderMap};
use serde::Serialize;
use ts_rs::TS;

/// Public transfer constraints.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FileRequestPreviewDto {
    #[ts(type = "number")]
    per_file: i64,
    #[ts(type = "number")]
    expires_at: i64,
}

pub async fn handle(
    State(state): State<FileRequestsState>,
    headers: HeaderMap,
) -> Result<Json<FileRequestPreviewDto>, ApiError> {
    let (per_file, expires_at) = state.preview(&token(&headers)?).await?;
    Ok(Json(FileRequestPreviewDto { per_file, expires_at }))
}
