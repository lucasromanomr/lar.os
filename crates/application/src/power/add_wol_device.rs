use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::power::{NewWolDevice, WolDevice, WolDeviceStore};

/// Use case: save a machine to wake later. The MAC address must be new.
#[derive(Clone)]
pub struct AddWolDevice {
    store: Arc<dyn WolDeviceStore>,
}

impl std::fmt::Debug for AddWolDevice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AddWolDevice").finish_non_exhaustive()
    }
}

impl AddWolDevice {
    pub fn new(store: Arc<dyn WolDeviceStore>) -> Self {
        Self { store }
    }

    /// `Conflict` when the MAC address is already saved (enforced by the store,
    /// so two concurrent adds of the same address cannot both win).
    pub async fn execute(&self, device: NewWolDevice) -> Result<WolDevice, DomainError> {
        self.store.add(&device).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::power::{DeviceName, MacAddress};

    use super::super::fakes::MemoryDevices;
    use super::*;

    #[tokio::test]
    async fn saves_and_refuses_a_duplicate_mac() {
        let store = Arc::new(MemoryDevices::default());
        let add = AddWolDevice::new(store.clone());
        let device = NewWolDevice {
            name: DeviceName::parse("Desktop").unwrap(),
            mac: MacAddress::parse("AA:BB:CC:00:11:22").unwrap(),
        };
        let saved = add.execute(device.clone()).await.unwrap();
        assert_eq!(saved.name.as_str(), "Desktop");
        let err = add.execute(device).await.unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)), "{err:?}");
        assert_eq!(store.list().await.unwrap().len(), 1);
    }
}
