use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_domain::files::RelativePath;
use serde::Deserialize;
use ts_rs::TS;

use super::{EntryDto, FilesState};
use crate::error::ApiError;

/// Body of `POST /api/v1/files/compress`: items of one folder, zipped next to them.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompressRequest {
    pub paths: Vec<String>,
}

pub async fn handle(
    State(state): State<FilesState>,
    Json(req): Json<CompressRequest>,
) -> Result<(StatusCode, Json<EntryDto>), ApiError> {
    let items = req
        .paths
        .iter()
        .map(|p| RelativePath::parse(p))
        .collect::<Result<Vec<_>, _>>()?;
    let entry = state.compress.execute(&items).await?;
    Ok((StatusCode::CREATED, Json(entry.into())))
}
