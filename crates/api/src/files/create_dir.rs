use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_domain::files::RelativePath;
use serde::Deserialize;
use ts_rs::TS;

use super::{EntryDto, FilesState};
use crate::error::ApiError;

/// Body of `POST /api/v1/files/mkdir`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CreateDirRequest {
    pub path: String,
}

pub async fn handle(
    State(state): State<FilesState>,
    Json(req): Json<CreateDirRequest>,
) -> Result<(StatusCode, Json<EntryDto>), ApiError> {
    let path = RelativePath::parse(&req.path)?;
    let entry = state.create_dir.execute(&path).await?;
    Ok((StatusCode::CREATED, Json(entry.into())))
}
