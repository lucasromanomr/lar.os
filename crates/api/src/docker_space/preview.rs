use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use lar_domain::docker_space::CleanupPlan;
use serde::Serialize;
use ts_rs::TS;

use super::{CleanupItemDto, CleanupScopeDto, DockerSpaceState, KeptItemDto};
use crate::error::ApiError;

/// What a cleanup would do, removing nothing.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CleanupPlanDto {
    /// In removal order: containers, images, volumes, build cache.
    pub remove: Vec<CleanupItemDto>,
    pub kept: Vec<KeptItemDto>,
    #[ts(type = "number")]
    pub reclaimable_bytes: u64,
}

impl From<CleanupPlan> for CleanupPlanDto {
    fn from(p: CleanupPlan) -> Self {
        Self {
            reclaimable_bytes: p.reclaimable(),
            remove: p.remove.into_iter().map(Into::into).collect(),
            kept: p.kept.into_iter().map(Into::into).collect(),
        }
    }
}

/// `POST /api/v1/docker/space/preview`: the plan; `400 docker_cleanup_empty`
/// without a category.
pub async fn handle(
    State(state): State<DockerSpaceState>,
    body: Result<Json<CleanupScopeDto>, JsonRejection>,
) -> Result<Json<CleanupPlanDto>, ApiError> {
    let Json(scope) = body?;
    Ok(Json(state.preview.execute(scope.into()).await?.into()))
}
