use axum::Json;
use axum::extract::State;
use lar_domain::docker_space::{CategoryUsage, SpaceUsage};
use serde::Serialize;
use ts_rs::TS;

use super::DockerSpaceState;
use crate::error::ApiError;

/// One category of the overview.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CategoryUsageDto {
    #[ts(type = "number")]
    pub count: u64,
    #[ts(type = "number")]
    pub size_bytes: u64,
    /// Not used now: images no container runs, stopped containers, unmounted volumes.
    #[ts(type = "number")]
    pub unused_count: u64,
    #[ts(type = "number")]
    pub unused_bytes: u64,
    /// What a cleanup would remove under the safety rules.
    #[ts(type = "number")]
    pub reclaimable_count: u64,
    #[ts(type = "number")]
    pub reclaimable_bytes: u64,
}

impl From<CategoryUsage> for CategoryUsageDto {
    fn from(c: CategoryUsage) -> Self {
        Self {
            count: c.count,
            size_bytes: c.size,
            unused_count: c.unused_count,
            unused_bytes: c.unused_size,
            reclaimable_count: c.reclaimable_count,
            reclaimable_bytes: c.reclaimable,
        }
    }
}

/// Docker's disk use by category.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DockerSpaceDto {
    pub images: CategoryUsageDto,
    pub containers: CategoryUsageDto,
    pub volumes: CategoryUsageDto,
    pub build_cache: CategoryUsageDto,
    #[ts(type = "number")]
    pub reclaimable_bytes: u64,
}

impl From<SpaceUsage> for DockerSpaceDto {
    fn from(u: SpaceUsage) -> Self {
        Self {
            reclaimable_bytes: u.reclaimable(),
            images: u.images.into(),
            containers: u.containers.into(),
            volumes: u.volumes.into(),
            build_cache: u.build_cache.into(),
        }
    }
}

/// `GET /api/v1/docker/space`: usage by category; `503` without Docker.
pub async fn handle(State(state): State<DockerSpaceState>) -> Result<Json<DockerSpaceDto>, ApiError> {
    Ok(Json(state.usage.execute().await?.into()))
}
