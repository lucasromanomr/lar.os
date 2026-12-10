use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_domain::files::RelativePath;
use serde::Deserialize;
use ts_rs::TS;

use super::{EntryDto, FilesState};
use crate::error::ApiError;

/// Body of `POST /api/v1/files/copy`. A taken name becomes "name copy"; `toDir` set to the
/// item's own folder duplicates it.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CopyRequest {
    pub from: String,
    pub to_dir: String,
}

pub async fn handle(
    State(state): State<FilesState>,
    Json(req): Json<CopyRequest>,
) -> Result<(StatusCode, Json<EntryDto>), ApiError> {
    let from = RelativePath::parse(&req.from)?;
    let to_dir = RelativePath::parse(&req.to_dir)?;
    let entry = state.copy.execute(&from, &to_dir).await?;
    Ok((StatusCode::CREATED, Json(entry.into())))
}
