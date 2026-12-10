use axum::Json;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use lar_domain::files::{Entry, EntryKind};
use serde::Serialize;
use ts_rs::TS;

use super::{ShareLinksState, grant_cookie};
use crate::error::ApiError;
use crate::files::rfc3339;

/// Answer of `GET /api/public/share/{token}`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SharedItemDto {
    /// A password is needed; send it to `.../unlock`.
    pub locked: bool,
    /// RFC 3339, UTC; `null` never expires.
    pub expires_at: Option<String>,
    /// `null` while locked.
    pub item: Option<SharedEntryDto>,
}

/// The shared file or folder itself.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SharedEntryDto {
    pub name: String,
    pub is_folder: bool,
    #[ts(type = "number")]
    pub size_bytes: u64,
    /// RFC 3339, UTC.
    pub modified: String,
}

impl From<Entry> for SharedEntryDto {
    fn from(e: Entry) -> Self {
        Self {
            name: e.name,
            is_folder: e.kind == EntryKind::Dir,
            size_bytes: e.size_bytes,
            modified: rfc3339(e.modified),
        }
    }
}

pub async fn handle(
    State(state): State<ShareLinksState>,
    Path(token): Path<String>,
    headers: HeaderMap,
) -> Result<Json<SharedItemDto>, ApiError> {
    let grant = grant_cookie::read(&headers);
    let seen = state.open.execute(&token, grant.as_ref()).await?;
    Ok(Json(SharedItemDto {
        locked: seen.locked,
        expires_at: seen.expires_at.map(rfc3339),
        item: seen.item.map(Into::into),
    }))
}
