use axum::Json;
use axum::extract::State;
use lar_application::cloud_drives::CloudDriveListing;
use serde::Serialize;
use ts_rs::TS;

use super::{CloudDriveDto, CloudDrivesState};
use crate::error::ApiError;

/// Reply of `GET /api/v1/cloud-drives`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CloudDriveListDto {
    /// Packages to install before any drive can work (`rclone`, `fuse3`); empty when ready.
    pub missing_packages: Vec<String>,
    pub drives: Vec<CloudDriveDto>,
}

impl From<CloudDriveListing> for CloudDriveListDto {
    fn from(l: CloudDriveListing) -> Self {
        Self {
            missing_packages: l.missing_packages.into_iter().map(str::to_owned).collect(),
            drives: l.drives.into_iter().map(Into::into).collect(),
        }
    }
}

/// `GET /api/v1/cloud-drives`: every drive with its live state, by name.
pub async fn handle(State(state): State<CloudDrivesState>) -> Result<Json<CloudDriveListDto>, ApiError> {
    Ok(Json(state.list.execute().await?.into()))
}
