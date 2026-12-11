//! `POST /api/v1/apps/{id}/repair-permissions`.

use axum::Json;
use axum::extract::{Path, State};
use lar_domain::apps::{AppId, OwnershipReport};
use serde::Serialize;
use ts_rs::TS;

use super::AppJobsState;
use crate::error::ApiError;

/// What "Repair permissions" changed in the app's data folders.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RepairPermissionsDto {
    /// Missing folders that were created.
    pub created: u32,
    /// Files and folders handed from root to the app's user.
    pub fixed: u32,
}

impl From<OwnershipReport> for RepairPermissionsDto {
    fn from(r: OwnershipReport) -> Self {
        Self {
            created: r.created,
            fixed: r.fixed,
        }
    }
}

/// Gives the app's data folders back to the user its containers run as.
pub async fn handle(
    State(state): State<AppJobsState>,
    Path(id): Path<String>,
) -> Result<Json<RepairPermissionsDto>, ApiError> {
    let report = state.repair_permissions.execute(&AppId::parse(&id)?).await?;
    Ok(Json(report.into()))
}
