use axum::Json;
use axum::extract::{Query, State};
use lar_domain::files::RelativePath;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{EntryDto, FilesState};
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    #[serde(default)]
    path: String,
}

/// Wire format of `GET /api/v1/files/list?path=<dir>`: folders first, then by name.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ListingDto {
    pub path: String,
    pub entries: Vec<EntryDto>,
}

pub async fn handle(
    State(state): State<FilesState>,
    Query(q): Query<ListQuery>,
) -> Result<Json<ListingDto>, ApiError> {
    let path = RelativePath::parse(&q.path)?;
    let entries = state.list.execute(&path).await?;
    Ok(Json(ListingDto {
        path: path.to_string(),
        entries: entries.into_iter().map(Into::into).collect(),
    }))
}
