use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_domain::files::{RelativePath, Tags};
use serde::Deserialize;
use ts_rs::TS;

use super::FilesState;
use crate::error::ApiError;

/// Body of `PUT /api/v1/files/tags`: the item's whole set of tags; `[]` removes them.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SetTagsRequest {
    pub path: String,
    pub tags: Vec<String>,
}

pub async fn handle(
    State(state): State<FilesState>,
    Json(req): Json<SetTagsRequest>,
) -> Result<StatusCode, ApiError> {
    let path = RelativePath::parse(&req.path)?;
    let tags = Tags::parse(req.tags.iter().map(String::as_str))?;
    state.set_tags.execute(&path, &tags).await?;
    Ok(StatusCode::NO_CONTENT)
}
