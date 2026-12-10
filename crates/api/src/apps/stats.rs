use axum::Json;
use axum::extract::{Path, State};
use lar_application::apps::AppUsage;
use lar_domain::apps::{AppId, ContainerUsage};
use serde::Serialize;
use ts_rs::TS;

use super::AppsState;
use crate::error::ApiError;

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ContainerUsageDto {
    pub name: String,
    pub service: Option<String>,
    /// Percent of one core; 4 busy cores read 400.
    pub cpu_percent: f32,
    #[ts(type = "number")]
    pub memory_bytes: u64,
    #[ts(type = "number")]
    pub memory_limit_bytes: u64,
}

impl From<ContainerUsage> for ContainerUsageDto {
    fn from(c: ContainerUsage) -> Self {
        Self {
            name: c.name,
            service: c.service,
            cpu_percent: c.stats.cpu_percent,
            memory_bytes: c.stats.memory_bytes,
            memory_limit_bytes: c.stats.memory_limit_bytes,
        }
    }
}

/// Body of `GET /api/v1/apps/{id}/stats`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppUsageDto {
    pub cpu_percent: f32,
    #[ts(type = "number")]
    pub memory_bytes: u64,
    pub containers: Vec<ContainerUsageDto>,
}

impl From<AppUsage> for AppUsageDto {
    fn from(u: AppUsage) -> Self {
        Self {
            cpu_percent: u.cpu_percent,
            memory_bytes: u.memory_bytes,
            containers: u.containers.into_iter().map(Into::into).collect(),
        }
    }
}

/// `GET /api/v1/apps/{id}/stats`: CPU and memory now (takes about a second).
pub async fn handle(
    State(state): State<AppsState>,
    Path(id): Path<String>,
) -> Result<Json<AppUsageDto>, ApiError> {
    let id = AppId::parse(&id)?;
    Ok(Json(state.stats.execute(&id).await?.into()))
}
