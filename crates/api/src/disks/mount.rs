use axum::Json;
use axum::extract::{Path, State};
use lar_domain::DomainError;
use serde::Serialize;
use ts_rs::TS;

use super::DisksState;
use crate::error::ApiError;

/// Reply of `POST /api/v1/disks/{partition}/mount`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MountedDto {
    pub mount_point: String,
}

pub async fn handle(
    State(state): State<DisksState>,
    Path(name): Path<String>,
) -> Result<Json<MountedDto>, ApiError> {
    // Spawned so a client that hangs up cannot cancel a mount halfway (the
    // directory cleanup and the mount lock both rely on running to the end).
    let at = tokio::spawn(async move { state.mount.execute(&name).await })
        .await
        .map_err(|e| DomainError::external("mount task", e))??;
    Ok(Json(MountedDto {
        mount_point: at.to_string_lossy().into_owned(),
    }))
}
