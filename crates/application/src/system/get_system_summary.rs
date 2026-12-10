use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::system::{SystemProbe, SystemSummary};

/// Use case: show the machine's summary on the dashboard.
#[derive(Clone)]
pub struct GetSystemSummary {
    probe: Arc<dyn SystemProbe>,
}

impl std::fmt::Debug for GetSystemSummary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetSystemSummary").finish_non_exhaustive()
    }
}

impl GetSystemSummary {
    pub fn new(probe: Arc<dyn SystemProbe>) -> Self {
        Self { probe }
    }

    pub async fn execute(&self) -> Result<SystemSummary, DomainError> {
        self.probe.summary().await
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use async_trait::async_trait;
    use lar_domain::system::{LoadAverage, Memory};

    use super::*;

    struct FakeProbe;

    #[async_trait]
    impl SystemProbe for FakeProbe {
        async fn summary(&self) -> Result<SystemSummary, DomainError> {
            Ok(SystemSummary {
                hostname: "pi".into(),
                uptime: Duration::from_secs(60),
                load: LoadAverage {
                    one: 0.1,
                    five: 0.2,
                    fifteen: 0.3,
                },
                memory: Memory {
                    total_bytes: 8,
                    available_bytes: 6,
                },
            })
        }
    }

    #[tokio::test]
    async fn returns_what_the_probe_reads() {
        let summary = GetSystemSummary::new(Arc::new(FakeProbe))
            .execute()
            .await
            .unwrap();
        assert_eq!(summary.hostname, "pi");
        assert_eq!(summary.memory.used_bytes(), 2);
    }
}
