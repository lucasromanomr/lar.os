use axum::Json;
use axum::extract::State;
use lar_domain::files::TrashItem;
use serde::Serialize;
use ts_rs::TS;

use super::entry::rfc3339;
use super::{EntryKindDto, FilesState};
use crate::error::ApiError;

/// One item of `GET /api/v1/files/trash`, newest first.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TrashItemDto {
    #[ts(type = "number")]
    pub id: i64,
    pub original_path: String,
    pub name: String,
    pub kind: EntryKindDto,
    #[ts(type = "number")]
    pub size_bytes: u64,
    /// RFC 3339, UTC.
    pub trashed_at: String,
}

impl From<TrashItem> for TrashItemDto {
    fn from(t: TrashItem) -> Self {
        Self {
            id: t.id,
            original_path: t.original_path.to_string(),
            name: t.name,
            kind: t.kind.into(),
            size_bytes: t.size_bytes,
            trashed_at: rfc3339(t.trashed_at),
        }
    }
}

pub async fn handle(State(state): State<FilesState>) -> Result<Json<Vec<TrashItemDto>>, ApiError> {
    let items = state.list_trash.execute().await?;
    Ok(Json(items.into_iter().map(Into::into).collect()))
}
