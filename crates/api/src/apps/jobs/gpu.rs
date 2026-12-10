use axum::Json;
use axum::extract::State;
use lar_domain::apps::GpuDevices;
use serde::Serialize;
use ts_rs::TS;

use super::AppJobsState;
use crate::error::ApiError;

/// GPU hardware an app can be given.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GpuDto {
    /// DRM render nodes, such as `/dev/dri/renderD128`.
    pub render_nodes: Vec<String>,
    /// V4L2 codec and media nodes (the Raspberry Pi's hardware codecs).
    pub video_devices: Vec<String>,
    /// Groups added to the app so it may open them.
    pub groups: Vec<u32>,
    /// Docker has the NVIDIA runtime.
    pub nvidia: bool,
    /// Anything at all to give.
    pub available: bool,
}

impl From<GpuDevices> for GpuDto {
    fn from(g: GpuDevices) -> Self {
        Self {
            available: g.any(),
            render_nodes: g.render_nodes,
            video_devices: g.video_devices,
            groups: g.groups,
            nvidia: g.nvidia,
        }
    }
}

/// `GET /api/v1/apps/gpu`: the GPU hardware apps can be given.
pub async fn handle(State(state): State<AppJobsState>) -> Result<Json<GpuDto>, ApiError> {
    Ok(Json(state.gpu.execute().await?.into()))
}
