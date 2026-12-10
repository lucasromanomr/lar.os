use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::network::{ChangeKind, NetworkControl, PendingChange, Ssid};

use super::{ChangeCoordinator, refuse_if_only_link_is_wifi, wifi_devices};

/// What forgetting a network did.
#[derive(Debug)]
pub enum Forgotten {
    /// The network was not in use: its profiles are gone already. The network
    /// manager's restore points only cover each device's active connection, so
    /// an inactive profile could not be brought back; the browser warns first.
    Now,
    /// The network was in use: forgotten under a restore point, like any
    /// change that can cut the server off, and undone unless confirmed.
    Pending(PendingChange),
}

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

    pub async fn execute(&self, ssid: &str) -> Result<Forgotten, DomainError> {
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
        if !in_use {
            // The reservation is held until here, so no other change runs meanwhile.
            self.control.forget_wifi(&ssid).await?;
            return Ok(Forgotten::Now);
        }
        refuse_if_only_link_is_wifi(&snapshot)?;
        reservation
            .apply(
                ChangeKind::ForgetWifi,
                &devices,
                None,
                self.control.forget_wifi(&ssid),
            )
            .await
            .map(Forgotten::Pending)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::fakes::{FakeNetwork, Fakes, rule_code};

    #[tokio::test]
    async fn forgets_network_not_in_use_at_once_even_on_wifi_only() {
        let f = Fakes::with(FakeNetwork::default().wifi_only());
        let uc = ForgetWifi::new(f.net.clone(), f.changes.clone());
        assert!(matches!(uc.execute("Vizinho").await.unwrap(), Forgotten::Now));
        assert_eq!(f.net.calls(), ["forget Vizinho"]);
        // No restore point, and nothing left waiting: the next change can start.
        assert!(f.guard.log().is_empty());
        assert!(matches!(uc.execute("Cafe").await.unwrap(), Forgotten::Now));
    }

    #[tokio::test]
    async fn refuses_to_forget_the_only_link() {
        let f = Fakes::with(FakeNetwork::default().wifi_only());
        let uc = ForgetWifi::new(f.net.clone(), f.changes.clone());
        assert_eq!(
            rule_code(uc.execute("Casa").await.unwrap_err()),
            "network_wifi_only_uplink"
        );
        assert!(f.net.calls().is_empty());
    }

    #[tokio::test]
    async fn forgets_network_in_use_when_cable_is_up() {
        let f = Fakes::default();
        let uc = ForgetWifi::new(f.net.clone(), f.changes.clone());
        assert!(matches!(uc.execute("Casa").await.unwrap(), Forgotten::Pending(_)));
        assert_eq!(f.net.calls(), ["forget Casa"]);
        assert!(f.guard.log().iter().any(|l| l.starts_with("create wlan0")));
        assert!(matches!(
            uc.execute("").await.unwrap_err(),
            DomainError::Invalid(_)
        ));
    }
}
