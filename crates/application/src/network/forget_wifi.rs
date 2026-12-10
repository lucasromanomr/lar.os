use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::network::{ChangeKind, NetworkControl, PendingChange, Ssid};

use super::{ChangeCoordinator, refuse_if_only_link_is_wifi, wifi_devices};

/// Use case: delete the saved profiles of a network, unless that network is the only way in.
#[derive(Clone)]
pub struct ForgetWifi {
    control: Arc<dyn NetworkControl>,
    changes: ChangeCoordinator,
}

opaque_debug!(ForgetWifi);

impl ForgetWifi {
    pub fn new(control: Arc<dyn NetworkControl>, changes: ChangeCoordinator) -> Self {
        Self { control, changes }
    }

    pub async fn execute(&self, ssid: &str) -> Result<PendingChange, DomainError> {
        let ssid = Ssid::parse(ssid)?;
        let reservation = self.changes.begin().await?;
        let snapshot = self.control.snapshot().await?;
        let devices = wifi_devices(&snapshot)?;
        let in_use = self
            .control
            .wifi_networks()
            .await?
            .iter()
            .any(|n| n.in_use && n.ssid == ssid);
        if in_use {
            refuse_if_only_link_is_wifi(&snapshot)?;
        }
        reservation
            .apply(
                ChangeKind::ForgetWifi,
                &devices,
                None,
                self.control.forget_wifi(&ssid),
            )
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::fakes::{FakeNetwork, Fakes};

    #[tokio::test]
    async fn forgets_network_not_in_use_even_on_wifi_only() {
        let f = Fakes::with(FakeNetwork::default().wifi_only());
        let uc = ForgetWifi::new(f.net.clone(), f.changes.clone());
        uc.execute("Vizinho").await.unwrap();
        assert_eq!(f.net.calls(), ["forget Vizinho"]);
    }

    #[tokio::test]
    async fn refuses_to_forget_the_only_link() {
        let f = Fakes::with(FakeNetwork::default().wifi_only());
        let uc = ForgetWifi::new(f.net.clone(), f.changes.clone());
        assert!(matches!(
            uc.execute("Casa").await.unwrap_err(),
            DomainError::Conflict(_)
        ));
        assert!(f.net.calls().is_empty());
    }

    #[tokio::test]
    async fn forgets_network_in_use_when_cable_is_up() {
        let f = Fakes::default();
        let uc = ForgetWifi::new(f.net.clone(), f.changes.clone());
        uc.execute("Casa").await.unwrap();
        assert_eq!(f.net.calls(), ["forget Casa"]);
        assert!(matches!(
            uc.execute("").await.unwrap_err(),
            DomainError::Invalid(_)
        ));
    }
}
