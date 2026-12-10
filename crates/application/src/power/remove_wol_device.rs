use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::power::WolDeviceStore;

/// Use case: forget a saved Wake-on-LAN device.
#[derive(Clone)]
pub struct RemoveWolDevice {
    store: Arc<dyn WolDeviceStore>,
}

impl std::fmt::Debug for RemoveWolDevice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoveWolDevice").finish_non_exhaustive()
    }
}

impl RemoveWolDevice {
    pub fn new(store: Arc<dyn WolDeviceStore>) -> Self {
        Self { store }
    }

    /// `NotFound` when there is no such device.
    pub async fn execute(&self, id: i64) -> Result<(), DomainError> {
        self.store.remove(id).await
    }
}
