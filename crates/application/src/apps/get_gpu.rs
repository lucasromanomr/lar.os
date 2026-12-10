//! What GPU hardware apps can be given, for the settings screen.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{GpuDevices, GpuProbe};

/// Use case: the server's GPU hardware.
#[derive(Clone)]
pub struct GetGpu {
    probe: Arc<dyn GpuProbe>,
}

impl std::fmt::Debug for GetGpu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetGpu").finish_non_exhaustive()
    }
}

impl GetGpu {
    /// Builds the use case.
    pub fn new(probe: Arc<dyn GpuProbe>) -> Self {
        Self { probe }
    }

    /// Looks now; hardware can be plugged in while the server runs.
    pub async fn execute(&self) -> Result<GpuDevices, DomainError> {
        self.probe.detect().await
    }
}
