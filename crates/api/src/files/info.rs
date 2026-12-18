use axum::Json;
use axum::extract::Query;
use lar_domain::files::{RelativePath, TreeInfo};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::Files;
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
pub struct InfoQuery {
    path: String,
}

/// What a file or folder holds, for "Get Info". Links count as themselves.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EntryInfoDto {
    #[ts(type = "number")]
    pub files: u64,
    /// Folders below the item, not counting the item itself.
    #[ts(type = "number")]
    pub folders: u64,
    #[ts(type = "number")]
    pub bytes: u64,
    /// The walk stopped early; the numbers are a lower bound.
    pub truncated: bool,
    // Installed apps with mounts here or below, visible only to administrators.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mounted_by: Option<Vec<String>>,
}

impl From<TreeInfo> for EntryInfoDto {
    fn from(info: TreeInfo) -> Self {
        Self {
            files: info.files,
            folders: info.folders,
            bytes: info.bytes,
            truncated: info.truncated,
            mounted_by: None,
        }
    }
}

/// `GET /api/v1/files/info?path=<item>`.
pub async fn handle(Files(state): Files, Query(q): Query<InfoQuery>) -> Result<Json<EntryInfoDto>, ApiError> {
    let path = RelativePath::parse(&q.path)?;
    let mut info = EntryInfoDto::from(state.info.execute(&path).await?);
    let apps = state.info.mounted_by(&path).await?;
    info.mounted_by = (!apps.is_empty()).then_some(apps);
    Ok(Json(info))
}
