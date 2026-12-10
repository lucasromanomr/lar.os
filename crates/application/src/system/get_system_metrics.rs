use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::system::{MetricsProbe, SystemMetrics};

/// Use case: show live CPU, memory, disk, network and temperature figures.
#[derive(Clone)]
pub struct GetSystemMetrics {
    probe: Arc<dyn MetricsProbe>,
}

impl std::fmt::Debug for GetSystemMetrics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetSystemMetrics").finish_non_exhaustive()
    }
}

impl GetSystemMetrics {
    pub fn new(probe: Arc<dyn MetricsProbe>) -> Self {
        Self { probe }
    }

    pub async fn execute(&self) -> Result<SystemMetrics, DomainError> {
        self.probe.metrics().await
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use lar_domain::system::{CpuUsage, MemoryUsage};

    use super::*;

    struct FakeProbe;

    #[async_trait]
    impl MetricsProbe for FakeProbe {
        async fn metrics(&self) -> Result<SystemMetrics, DomainError> {
            Ok(SystemMetrics {
                cpu: CpuUsage {
                    total_percent: 50.0,
                    per_core_percent: vec![25.0, 75.0],
                },
                memory: MemoryUsage {
                    total_bytes: 8,
                    used_bytes: 2,
                    swap_total_bytes: 0,
                    swap_used_bytes: 0,
                },
                disks: vec![],
                network: vec![],
                temperature_celsius: None,
            })
        }
    }

    #[tokio::test]
    async fn returns_what_the_probe_samples() {
        let m = GetSystemMetrics::new(Arc::new(FakeProbe))
            .execute()
            .await
            .unwrap();
        assert_eq!(m.cpu.per_core_percent, [25.0, 75.0]);
        assert_eq!(m.temperature_celsius, None);
    }
}
