use axum::Json;

use lar_domain::files::RelativePath;
use serde::Deserialize;
use ts_rs::TS;

use super::{EntryDto, Files};
use crate::error::ApiError;

/// Body of `POST /api/v1/files/move`: the item keeps its name inside `toDir`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MoveRequest {
    pub from: String,
    pub to_dir: String,
}

pub async fn handle(Files(state): Files, Json(req): Json<MoveRequest>) -> Result<Json<EntryDto>, ApiError> {
    let from = RelativePath::parse(&req.from)?;
    let to_dir = RelativePath::parse(&req.to_dir)?;
    Ok(Json(state.move_entry.execute(&from, &to_dir).await?.into()))
}
