use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::power::{WolDevice, WolDeviceStore};

/// Use case: list the saved Wake-on-LAN devices.
#[derive(Clone)]
pub struct ListWolDevices {
    store: Arc<dyn WolDeviceStore>,
}

impl std::fmt::Debug for ListWolDevices {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListWolDevices").finish_non_exhaustive()
    }
}

impl ListWolDevices {
    pub fn new(store: Arc<dyn WolDeviceStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self) -> Result<Vec<WolDevice>, DomainError> {
        self.store.list().await
    }
}
