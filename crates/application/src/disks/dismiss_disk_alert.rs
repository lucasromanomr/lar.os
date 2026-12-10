use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::disks::AlertStore;

/// Use case: mark a disk alert as seen.
#[derive(Clone)]
pub struct DismissDiskAlert {
    alerts: Arc<dyn AlertStore>,
}

impl std::fmt::Debug for DismissDiskAlert {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DismissDiskAlert").finish_non_exhaustive()
    }
}

impl DismissDiskAlert {
    pub fn new(alerts: Arc<dyn AlertStore>) -> Self {
        Self { alerts }
    }

    pub async fn execute(&self, id: i64) -> Result<(), DomainError> {
        self.alerts.dismiss(id).await
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use lar_domain::disks::{HealthStatus, NewDiskAlert};

    use super::super::ListDiskAlerts;
    use super::super::fakes::{FakeAlerts, name};
    use super::*;

    #[tokio::test]
    async fn dismisses_and_lists() {
        let store = Arc::new(FakeAlerts::default());
        let alert = store
            .record(NewDiskAlert {
                disk: name("sda"),
                model: None,
                serial: None,
                previous: HealthStatus::Healthy,
                current: HealthStatus::Warning,
                issues: vec![],
                created_at: SystemTime::UNIX_EPOCH,
            })
            .await
            .unwrap();
        DismissDiskAlert::new(store.clone())
            .execute(alert.id)
            .await
            .unwrap();
        let list = ListDiskAlerts::new(store.clone()).execute().await.unwrap();
        assert!(list[0].dismissed);
        let missing = DismissDiskAlert::new(store).execute(99).await;
        assert!(matches!(missing, Err(DomainError::NotFound(_))));
    }
}
