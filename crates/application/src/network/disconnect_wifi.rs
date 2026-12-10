use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::network::{ChangeKind, LinkState, NetworkControl, PendingChange};

use super::{ChangeCoordinator, refuse_if_only_link_is_wifi, wifi_devices};

/// Use case: drop the Wi-Fi connection, unless it is the only way in.
#[derive(Clone)]
pub struct DisconnectWifi {
    control: Arc<dyn NetworkControl>,
    changes: ChangeCoordinator,
}

opaque_debug!(DisconnectWifi);

impl DisconnectWifi {
    pub fn new(control: Arc<dyn NetworkControl>, changes: ChangeCoordinator) -> Self {
        Self { control, changes }
    }

    pub async fn execute(&self) -> Result<PendingChange, DomainError> {
        let reservation = self.changes.begin().await?;
        let snapshot = self.control.snapshot().await?;
        let devices = wifi_devices(&snapshot)?;
        let active = snapshot
            .wifi()
            .any(|i| matches!(i.state, LinkState::Connected | LinkState::Connecting));
        if !active {
            return Err(DomainError::Conflict("Wi-Fi is not connected".into()));
        }
        refuse_if_only_link_is_wifi(&snapshot)?;
        reservation
            .apply(
                ChangeKind::DisconnectWifi,
                &devices,
                None,
                self.control.disconnect_wifi(),
            )
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::fakes::{FakeNetwork, Fakes};

    #[tokio::test]
    async fn disconnects_when_cable_is_up() {
        let f = Fakes::default();
        let uc = DisconnectWifi::new(f.net.clone(), f.changes.clone());
        assert_eq!(uc.execute().await.unwrap().kind, ChangeKind::DisconnectWifi);
        assert_eq!(f.net.calls(), ["disconnect"]);
    }

    #[tokio::test]
    async fn refuses_to_cut_the_only_link() {
        let f = Fakes::with(FakeNetwork::default().wifi_only());
        let uc = DisconnectWifi::new(f.net.clone(), f.changes.clone());
        assert!(matches!(
            uc.execute().await.unwrap_err(),
            DomainError::Rule {
                code: "network_wifi_only_uplink",
                ..
            }
        ));
        assert!(f.net.calls().is_empty());
        assert!(f.guard.log().is_empty());
        // The refusal released the slot.
        f.net.snapshot.lock().unwrap().interfaces[0].gateway = Some("192.168.8.1".into());
        assert!(uc.execute().await.is_ok());
    }

    #[tokio::test]
    async fn nothing_to_disconnect() {
        let f = Fakes::default();
        f.net.snapshot.lock().unwrap().interfaces[1].state = LinkState::Disconnected;
        let uc = DisconnectWifi::new(f.net.clone(), f.changes.clone());
        assert!(matches!(
            uc.execute().await.unwrap_err(),
            DomainError::Conflict(_)
        ));
    }
}
