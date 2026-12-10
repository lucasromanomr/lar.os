use axum::Json;
use axum::extract::State;
use lar_domain::files::{FileName, RelativePath};
use serde::Deserialize;
use ts_rs::TS;

use super::{EntryDto, FilesState};
use crate::error::ApiError;

/// Body of `POST /api/v1/files/rename`: `newName` is a single name, not a path.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RenameRequest {
    pub path: String,
    pub new_name: String,
}

pub async fn handle(
    State(state): State<FilesState>,
    Json(req): Json<RenameRequest>,
) -> Result<Json<EntryDto>, ApiError> {
    let path = RelativePath::parse(&req.path)?;
    let new_name = FileName::parse(&req.new_name)?;
    Ok(Json(state.rename.execute(&path, &new_name).await?.into()))
}
