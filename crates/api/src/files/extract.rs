use axum::Json;

use axum::http::StatusCode;
use lar_domain::files::RelativePath;
use serde::Deserialize;
use ts_rs::TS;

use super::{EntryDto, Files};
use crate::error::ApiError;

/// Body of `POST /api/v1/files/extract`: a `.zip`, `.tar` or `.tar.gz`, unpacked into a new folder next to it.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExtractRequest {
    pub path: String,
}

pub async fn handle(
    Files(state): Files,
    Json(req): Json<ExtractRequest>,
) -> Result<(StatusCode, Json<EntryDto>), ApiError> {
    let path = RelativePath::parse(&req.path)?;
    let entry = state.extract.execute(&path).await?;
    Ok((StatusCode::CREATED, Json(entry.into())))
}
