use axum::Json;
use axum::extract::State;
use lar_application::remote_mounts::RemoteMountListing;
use serde::Serialize;
use ts_rs::TS;

use super::{RemoteMountDto, RemoteMountsState};
use crate::error::ApiError;

/// Reply of `GET /api/v1/remote-mounts`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RemoteMountListDto {
    /// `mount.cifs` (package `cifs-utils`) is installed.
    pub smb_available: bool,
    /// `mount.nfs` (package `nfs-common`) is installed.
    pub nfs_available: bool,
    pub mounts: Vec<RemoteMountDto>,
}

impl From<RemoteMountListing> for RemoteMountListDto {
    fn from(l: RemoteMountListing) -> Self {
        Self {
            smb_available: l.smb_helper,
            nfs_available: l.nfs_helper,
            mounts: l.mounts.into_iter().map(Into::into).collect(),
        }
    }
}

pub async fn handle(State(state): State<RemoteMountsState>) -> Result<Json<RemoteMountListDto>, ApiError> {
    Ok(Json(state.list.execute().await?.into()))
}
