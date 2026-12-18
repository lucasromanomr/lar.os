//! Replace the upload tag rules of a personal folder.

use axum::Json;
use axum::extract::Query;
use axum::http::StatusCode;

use super::Files;
use super::upload_tags::{FolderQuery, UploadTagRuleDto, parse};
use crate::error::ApiError;

pub async fn handle(
    Files(state): Files,
    Query(q): Query<FolderQuery>,
    Json(draft): Json<Vec<UploadTagRuleDto>>,
) -> Result<StatusCode, ApiError> {
    let dir = q.personal_path()?;
    state.upload_tags.save(&dir, &parse(&draft)?).await?;
    Ok(StatusCode::NO_CONTENT)
}
