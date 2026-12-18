//! The optional estimate for an install sheet.

use axum::Json;
use axum::extract::{Path, State};
use lar_domain::apps::AppId;
use serde::Serialize;
use ts_rs::TS;

use super::AppJobsState;
use crate::error::ApiError;

/// Missing values are unknown. Zero means nothing needs to be transferred.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InstallCostDto {
    pub arch: String,
    #[ts(type = "number | null")]
    pub free_bytes: Option<u64>,
    #[ts(type = "number | null")]
    pub download_bytes: Option<u64>,
    #[ts(type = "number | null")]
    pub cached_bytes: Option<u64>,
}

/// Gets machine limits and missing image layers for an existing store entry.
pub async fn handle(
    State(state): State<AppJobsState>,
    Path(id): Path<String>,
) -> Result<Json<InstallCostDto>, ApiError> {
    let cost = state.plan.cost(&AppId::parse(&id)?).await?;
    Ok(Json(InstallCostDto {
        arch: cost.arch,
        free_bytes: cost.free_bytes,
        download_bytes: cost.transfer.map(|t| t.download),
        cached_bytes: cost.transfer.map(|t| t.cached),
    }))
}
