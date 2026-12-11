//! `/api/v1/files/index`: the file index's state, the on/off switch and "Update now".

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_application::files::FileIndexStatus;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::FilesState;
use super::entry::rfc3339;
use crate::error::ApiError;

/// The file index as Settings › Files shows it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FileIndexDto {
    pub enabled: bool,
    /// A full pass finished: searches use the index (until then they walk the disk).
    pub ready: bool,
    /// `idle`, `scanning` or `paused` (waiting for the server to be quiet).
    pub activity: String,
    #[ts(type = "number")]
    pub items: u64,
    /// When the last pass finished (RFC 3339), `null` before the first.
    pub last_pass: Option<String>,
}

impl From<FileIndexStatus> for FileIndexDto {
    fn from(status: FileIndexStatus) -> Self {
        Self {
            enabled: status.settings.enabled,
            ready: status.settings.ready,
            activity: status.activity.as_str().to_owned(),
            items: status.items,
            last_pass: status.settings.last_pass.map(rfc3339),
        }
    }
}

/// Body of `PUT /api/v1/files/index`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SetFileIndexRequest {
    pub enabled: bool,
}

/// `GET /api/v1/files/index`.
pub async fn get(State(state): State<FilesState>) -> Result<Json<FileIndexDto>, ApiError> {
    Ok(Json(state.index_status.execute().await?.into()))
}

/// `PUT /api/v1/files/index`: turns it on (a pass starts) or off (every item is forgotten).
pub async fn put(
    State(state): State<FilesState>,
    Json(req): Json<SetFileIndexRequest>,
) -> Result<Json<FileIndexDto>, ApiError> {
    state.set_index.set_enabled(req.enabled).await?;
    Ok(Json(state.index_status.execute().await?.into()))
}

/// `POST /api/v1/files/index/refresh`: asks for a pass now; 409 `file_index_off` while off.
pub async fn refresh(State(state): State<FilesState>) -> Result<StatusCode, ApiError> {
    state.set_index.refresh().await?;
    Ok(StatusCode::ACCEPTED)
}
