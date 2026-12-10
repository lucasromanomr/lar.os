use axum::Json;
use axum::extract::{Query, State};
use lar_domain::DomainError;
use lar_domain::files::{RelativePath, TagColor};
use serde::Deserialize;

use super::{FilesState, SearchResultDto};
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
pub struct TaggedQuery {
    #[serde(default)]
    path: String,
    color: String,
}

/// `GET /api/v1/files/tagged?path=<dir>&color=<colour>`: every item of that colour below `dir`.
pub async fn handle(
    State(state): State<FilesState>,
    Query(q): Query<TaggedQuery>,
) -> Result<Json<SearchResultDto>, ApiError> {
    let dir = RelativePath::parse(&q.path)?;
    let color = TagColor::parse(&q.color)
        .ok_or_else(|| DomainError::Invalid(format!("unknown tag colour {}", q.color)))?;
    let result = state.find_tagged.execute(&dir, color).await?;
    Ok(Json(SearchResultDto {
        entries: result.entries.into_iter().map(Into::into).collect(),
        truncated: result.truncated,
    }))
}
