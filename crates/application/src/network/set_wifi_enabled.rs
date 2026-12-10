use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::network::{ChangeKind, NetworkControl, PendingChange, RequestOrigin};

use super::{ChangeCoordinator, refuse_if_only_link_is_wifi, wifi_devices};

/// Use case: turn the Wi-Fi radio on or off. Off is refused when Wi-Fi is the
/// only way in, or when it carries the request asking for it: the network
/// manager's restore point does not bring the radio back (it restores device
/// connections, not the global `WirelessEnabled` switch), so a radio turned off
/// under the browser would stay off.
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

    /// `origin` is the connection the request came in on.
    pub async fn execute(&self, enabled: bool, origin: RequestOrigin) -> Result<PendingChange, DomainError> {
        let reservation = self.changes.begin().await?;
        let snapshot = self.control.snapshot().await?;
        let devices = wifi_devices(&snapshot)?;
        let kind = if enabled {
            ChangeKind::WifiOn
        } else {
            refuse_if_only_link_is_wifi(&snapshot)?;
            if snapshot.wifi_carries(&origin) {
                return Err(DomainError::conflict(
                    "network_wifi_carries_request",
                    "this page reaches the server over Wi-Fi; turn the radio off from a cable connection",
                ));
            }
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
    use crate::network::fakes::{FakeNetwork, Fakes, rule_code};

    #[tokio::test]
    async fn refuses_off_when_the_request_came_over_wifi() {
        let f = Fakes::with(FakeNetwork::default().wifi_address("192.168.8.20/24"));
        let uc = SetWifiEnabled::new(f.net.clone(), f.changes.clone());
        let over_wifi = RequestOrigin {
            server: "192.168.8.20".parse().ok(),
            client: "192.168.8.50".parse().ok(),
        };
        let e = uc.execute(false, over_wifi).await.unwrap_err();
        assert_eq!(rule_code(e), "network_wifi_carries_request");
        assert!(f.net.calls().is_empty());
        // Over the cable it goes through.
        let over_cable = RequestOrigin {
            server: "192.168.1.10".parse().ok(),
            client: "192.168.1.50".parse().ok(),
        };
        assert_eq!(
            uc.execute(false, over_cable).await.unwrap().kind,
            ChangeKind::WifiOff
        );
    }

    #[tokio::test]
    async fn turning_on_ignores_where_the_request_came_from() {
        let f = Fakes::with(FakeNetwork::default().wifi_address("192.168.8.20/24"));
        let uc = SetWifiEnabled::new(f.net.clone(), f.changes.clone());
        let over_wifi = RequestOrigin {
            server: "192.168.8.20".parse().ok(),
            client: None,
        };
        assert_eq!(
            uc.execute(true, over_wifi).await.unwrap().kind,
            ChangeKind::WifiOn
        );
    }

    #[tokio::test]
    async fn turns_off_when_cable_is_up() {
        let f = Fakes::default();
        let uc = SetWifiEnabled::new(f.net.clone(), f.changes.clone());
        assert_eq!(
            uc.execute(false, RequestOrigin::default()).await.unwrap().kind,
            ChangeKind::WifiOff
        );
        assert_eq!(f.net.calls(), ["wifi false"]);
    }

    #[tokio::test]
    async fn refuses_off_on_wifi_only_but_allows_on() {
        let f = Fakes::with(FakeNetwork::default().wifi_only());
        let uc = SetWifiEnabled::new(f.net.clone(), f.changes.clone());
        assert_eq!(
            rule_code(uc.execute(false, RequestOrigin::default()).await.unwrap_err()),
            "network_wifi_only_uplink"
        );
        assert_eq!(
            uc.execute(true, RequestOrigin::default()).await.unwrap().kind,
            ChangeKind::WifiOn
        );
    }
}
