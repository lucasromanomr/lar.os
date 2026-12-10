use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use lar_domain::docker_space::{CleanupReport, FailedItem};
use serde::Serialize;
use ts_rs::TS;

use super::{CleanupItemDto, CleanupScopeDto, DockerSpaceState};
use crate::error::ApiError;

/// An item Docker refused to remove. The reason is in the server log.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FailedItemDto {
    pub item: CleanupItemDto,
}

impl From<FailedItem> for FailedItemDto {
    fn from(f: FailedItem) -> Self {
        Self { item: f.item.into() }
    }
}

/// What a cleanup did.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CleanupReportDto {
    pub removed: Vec<CleanupItemDto>,
    pub failed: Vec<FailedItemDto>,
    #[ts(type = "number")]
    pub freed_bytes: u64,
}

impl From<CleanupReport> for CleanupReportDto {
    fn from(r: CleanupReport) -> Self {
        Self {
            removed: r.removed.into_iter().map(Into::into).collect(),
            failed: r.failed.into_iter().map(Into::into).collect(),
            freed_bytes: r.freed,
        }
    }
}

/// `POST /api/v1/docker/space/clean`: removes what the categories allow now;
/// `400 docker_cleanup_empty`, `409 docker_cleanup_running`.
pub async fn handle(
    State(state): State<DockerSpaceState>,
    body: Result<Json<CleanupScopeDto>, JsonRejection>,
) -> Result<Json<CleanupReportDto>, ApiError> {
    let Json(scope) = body?;
    Ok(Json(state.clean.execute(scope.into()).await?.into()))
}
