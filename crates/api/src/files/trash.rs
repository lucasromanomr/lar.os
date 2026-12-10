use axum::Json;
use axum::extract::State;
use lar_domain::files::RelativePath;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::FilesState;
use crate::error::ApiError;

/// Body of `POST /api/v1/files/trash`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TrashRequest {
    pub path: String,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TrashedDto {
    #[ts(type = "number")]
    pub id: i64,
}

pub async fn handle(
    State(state): State<FilesState>,
    Json(req): Json<TrashRequest>,
) -> Result<Json<TrashedDto>, ApiError> {
    let path = RelativePath::parse(&req.path)?;
    let item = state.trash.execute(&path).await?;
    Ok(Json(TrashedDto { id: item.id }))
}
