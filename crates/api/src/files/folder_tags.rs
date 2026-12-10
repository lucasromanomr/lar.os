use axum::Json;
use axum::extract::{Query, State};
use lar_domain::files::RelativePath;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::FilesState;
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
pub struct FolderTagsQuery {
    #[serde(default)]
    path: String,
}

/// One tagged item of a folder.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaggedItemDto {
    pub name: String,
    /// Colours in display order: `red`, `orange`, `yellow`, `green`, `blue`, `purple`, `gray`.
    pub tags: Vec<String>,
}

/// Wire format of `GET /api/v1/files/tags?path=<dir>`: only the items that have tags.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FolderTagsDto {
    pub items: Vec<TaggedItemDto>,
}

pub async fn handle(
    State(state): State<FilesState>,
    Query(q): Query<FolderTagsQuery>,
) -> Result<Json<FolderTagsDto>, ApiError> {
    let dir = RelativePath::parse(&q.path)?;
    let items = state.folder_tags.execute(&dir).await?;
    Ok(Json(FolderTagsDto {
        items: items
            .into_iter()
            .map(|(name, tags)| TaggedItemDto {
                name,
                tags: tags.colors().iter().map(|c| c.as_str().to_owned()).collect(),
            })
            .collect(),
    }))
}
