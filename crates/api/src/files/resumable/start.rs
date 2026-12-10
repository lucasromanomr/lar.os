use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_domain::files::{FileName, RelativePath, UploadTarget};
use serde::Deserialize;
use ts_rs::TS;

use super::UploadSessionDto;
use crate::error::ApiError;
use crate::files::FilesState;

/// Body of `POST /api/v1/files/uploads`: where the file goes and its full size in bytes.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StartUploadRequest {
    #[serde(default)]
    pub dir: String,
    pub name: String,
    #[ts(type = "number")]
    pub size: u64,
    #[serde(default)]
    pub overwrite: bool,
}

pub async fn handle(
    State(state): State<FilesState>,
    Json(req): Json<StartUploadRequest>,
) -> Result<(StatusCode, Json<UploadSessionDto>), ApiError> {
    let target = UploadTarget {
        dir: RelativePath::parse(&req.dir)?,
        name: FileName::parse(&req.name)?,
        size: req.size,
        overwrite: req.overwrite,
    };
    let session = state.start_upload.execute(target).await?;
    Ok((StatusCode::CREATED, Json(session.into())))
}
