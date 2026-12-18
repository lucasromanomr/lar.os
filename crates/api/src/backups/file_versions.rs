//! Administrator-only lookup of previous versions in a saved plan.

use axum::Json;
use axum::extract::{Path, Query, State};
use lar_domain::backups::{FileVersion, PlanId};
use lar_domain::files::RelativePath;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::BackupsState;
use crate::error::ApiError;

/// A path relative to the Files root.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct FileVersionInputDto {
    pub path: String,
}

/// A single file's size at a given backup time. No absolute paths.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FileVersionDto {
    pub snapshot: String,
    pub time: String,
    #[ts(type = "number")]
    pub size_bytes: u64,
}

impl From<FileVersion> for FileVersionDto {
    fn from(value: FileVersion) -> Self {
        Self {
            snapshot: value.snapshot.to_string(),
            time: super::dto::rfc3339(value.time),
            size_bytes: value.size_bytes,
        }
    }
}

/// GET /plans/{id}/versions for the selected regular file.
pub async fn handle(
    State(state): State<BackupsState>,
    Path(id): Path<i64>,
    Query(input): Query<FileVersionInputDto>,
) -> Result<Json<Vec<FileVersionDto>>, ApiError> {
    let path = RelativePath::parse(&input.path)?;
    let list = state.versions.execute(PlanId(id), &path).await?;
    Ok(Json(list.into_iter().map(Into::into).collect()))
}
