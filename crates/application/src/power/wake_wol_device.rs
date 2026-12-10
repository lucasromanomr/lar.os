use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::power::{WakeSender, WolDevice, WolDeviceStore};

/// Use case: send a magic packet to a saved device.
#[derive(Clone)]
pub struct WakeWolDevice {
    store: Arc<dyn WolDeviceStore>,
    sender: Arc<dyn WakeSender>,
}

impl std::fmt::Debug for WakeWolDevice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WakeWolDevice").finish_non_exhaustive()
    }
}

impl WakeWolDevice {
    pub fn new(store: Arc<dyn WolDeviceStore>, sender: Arc<dyn WakeSender>) -> Self {
        Self { store, sender }
    }

    /// Wakes device `id`; `NotFound` when there is no such device.
    pub async fn execute(&self, id: i64) -> Result<WolDevice, DomainError> {
        let device = self.store.get(id).await?;
        self.sender.send(&device.mac).await?;
        Ok(device)
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::power::{DeviceName, MacAddress, NewWolDevice};

    use super::super::fakes::{MemoryDevices, RecordingSender};
    use super::*;

    #[tokio::test]
    async fn wakes_the_saved_mac_and_only_known_devices() {
        let store = Arc::new(MemoryDevices::default());
        let mac = MacAddress::parse("AA:BB:CC:00:11:22").unwrap();
        let saved = store
            .add(&NewWolDevice {
                name: DeviceName::parse("NAS").unwrap(),
                mac,
            })
            .await
            .unwrap();
        let sender = Arc::new(RecordingSender::default());
        let wake = WakeWolDevice::new(store, sender.clone());
        wake.execute(saved.id).await.unwrap();
        assert_eq!(sender.sent(), [mac]);
        let err = wake.execute(saved.id + 1).await.unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)), "{err:?}");
        assert_eq!(sender.sent().len(), 1);
    }
}
