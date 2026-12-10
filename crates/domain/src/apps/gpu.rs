//! Graphics and video hardware apps can use for transcoding or machine learning.

use async_trait::async_trait;

use crate::DomainError;

/// Whether the app gets the server's GPU.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GpuMode {
    /// As the app's file says.
    #[default]
    None,
    /// Everything [`GpuProbe`] finds: device nodes with their groups, or the NVIDIA runtime.
    Auto,
}

/// GPU hardware found on the server.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GpuDevices {
    /// DRM render nodes (`/dev/dri/renderD128`): VA-API, OpenCL, Vulkan.
    pub render_nodes: Vec<String>,
    /// V4L2 codec and media nodes (`/dev/video10`.., `/dev/media0`..), the Raspberry Pi's hardware codecs.
    pub video_devices: Vec<String>,
    /// Group ids owning those nodes, so a non-root process in the container may open them.
    pub groups: Vec<u32>,
    /// Docker has the NVIDIA container runtime.
    pub nvidia: bool,
}

impl GpuDevices {
    /// Whether anything usable was found.
    pub fn any(&self) -> bool {
        self.nvidia || !self.render_nodes.is_empty() || !self.video_devices.is_empty()
    }

    /// Every device node, render nodes first.
    pub fn nodes(&self) -> impl Iterator<Item = &String> {
        self.render_nodes.iter().chain(&self.video_devices)
    }
}

/// Port: finds GPU hardware on the server.
#[async_trait]
pub trait GpuProbe: Send + Sync {
    /// What the server has now; nothing found is an empty answer, not an error.
    async fn detect(&self) -> Result<GpuDevices, DomainError>;
}
