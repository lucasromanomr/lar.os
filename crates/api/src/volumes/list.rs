use axum::Json;
use axum::extract::State;
use lar_domain::volumes::{Volume, VolumeKind};
use serde::Serialize;
use ts_rs::TS;

use super::VolumesState;
use crate::error::ApiError;

/// Where a volume comes from.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum VolumeKindDto {
    Usb,
    Smb,
    Nfs,
    /// A cloud drive (Google Drive).
    Cloud,
}

/// One USB partition or network mount under `Volumes/`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct VolumeDto {
    pub name: String,
    /// Relative to the files root, e.g. `Volumes/Photos`; usable with the files API.
    pub path: String,
    pub kind: VolumeKindDto,
    pub mounted: bool,
    /// `null` while unmounted or when the share does not answer.
    #[ts(type = "number | null")]
    pub total_bytes: Option<u64>,
    #[ts(type = "number | null")]
    pub used_bytes: Option<u64>,
}

impl From<Volume> for VolumeDto {
    fn from(v: Volume) -> Self {
        Self {
            name: v.name,
            path: v.path.to_string(),
            kind: match v.kind {
                VolumeKind::Usb => VolumeKindDto::Usb,
                VolumeKind::Smb => VolumeKindDto::Smb,
                VolumeKind::Nfs => VolumeKindDto::Nfs,
                VolumeKind::Cloud => VolumeKindDto::Cloud,
            },
            mounted: v.mounted,
            total_bytes: v.total_bytes,
            used_bytes: v.used_bytes,
        }
    }
}

/// `GET /api/v1/volumes`: by name.
pub async fn handle(State(state): State<VolumesState>) -> Result<Json<Vec<VolumeDto>>, ApiError> {
    let volumes = state.list.execute().await?;
    Ok(Json(volumes.into_iter().map(Into::into).collect()))
}
