use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::network::{ChangeKind, NetworkControl, PendingChange};

use super::{ChangeCoordinator, refuse_if_only_link_is_wifi, wifi_devices};

/// Use case: turn the Wi-Fi radio on or off. Off is refused when Wi-Fi is the only way in.
#[derive(Clone)]
pub struct SetWifiEnabled {
    control: Arc<dyn NetworkControl>,
    changes: ChangeCoordinator,
}

opaque_debug!(SetWifiEnabled);

impl SetWifiEnabled {
    pub fn new(control: Arc<dyn NetworkControl>, changes: ChangeCoordinator) -> Self {
        Self { control, changes }
    }

    pub async fn execute(&self, enabled: bool) -> Result<PendingChange, DomainError> {
        let reservation = self.changes.begin().await?;
        let snapshot = self.control.snapshot().await?;
        let devices = wifi_devices(&snapshot)?;
        let kind = if enabled {
            ChangeKind::WifiOn
        } else {
            refuse_if_only_link_is_wifi(&snapshot)?;
            ChangeKind::WifiOff
        };
        reservation
            .apply(kind, &devices, None, self.control.set_wifi_enabled(enabled))
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::fakes::{FakeNetwork, Fakes};

    #[tokio::test]
    async fn turns_off_when_cable_is_up() {
        let f = Fakes::default();
        let uc = SetWifiEnabled::new(f.net.clone(), f.changes.clone());
        assert_eq!(uc.execute(false).await.unwrap().kind, ChangeKind::WifiOff);
        assert_eq!(f.net.calls(), ["wifi false"]);
    }

    #[tokio::test]
    async fn refuses_off_on_wifi_only_but_allows_on() {
        let f = Fakes::with(FakeNetwork::default().wifi_only());
        let uc = SetWifiEnabled::new(f.net.clone(), f.changes.clone());
        assert!(matches!(
            uc.execute(false).await.unwrap_err(),
            DomainError::Conflict(_)
        ));
        assert_eq!(uc.execute(true).await.unwrap().kind, ChangeKind::WifiOn);
    }
}
