use axum::Json;
use axum::extract::{Path, State};
use lar_domain::cloud_drives::CloudDrivePatch;
use serde::Deserialize;
use ts_rs::TS;

use super::{CloudDriveDto, CloudDrivesState, detached};
use crate::error::ApiError;

/// Body of `PATCH /api/v1/cloud-drives/{id}`; missing fields stay as they are.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateCloudDriveRequest {
    #[ts(optional)]
    pub name: Option<String>,
    #[ts(optional)]
    pub read_only: Option<bool>,
    #[ts(optional)]
    pub auto_mount: Option<bool>,
}

/// A mounted drive whose name or read-only flag changes is mounted again;
/// `409` when it is busy.
pub async fn handle(
    State(state): State<CloudDrivesState>,
    Path(id): Path<i64>,
    Json(req): Json<UpdateCloudDriveRequest>,
) -> Result<Json<CloudDriveDto>, ApiError> {
    let patch = CloudDrivePatch {
        name: req.name,
        read_only: req.read_only,
        auto_mount: req.auto_mount,
        // Changes only with a new sign-in (`POST /{id}/connect`).
        client: None,
    };
    let view = detached(async move { state.update.execute(id, patch).await }).await?;
    Ok(Json(view.into()))
}
