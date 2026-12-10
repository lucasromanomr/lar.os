use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::disks::{AlertStore, DiskAlert};

/// How many alerts the list shows.
const RECENT: u32 = 100;

/// Use case: the newest disk alerts, dismissed ones included.
#[derive(Clone)]
pub struct ListDiskAlerts {
    alerts: Arc<dyn AlertStore>,
}

impl std::fmt::Debug for ListDiskAlerts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListDiskAlerts").finish_non_exhaustive()
    }
}

impl ListDiskAlerts {
    pub fn new(alerts: Arc<dyn AlertStore>) -> Self {
        Self { alerts }
    }

    pub async fn execute(&self) -> Result<Vec<DiskAlert>, DomainError> {
        self.alerts.recent(RECENT).await
    }
}
