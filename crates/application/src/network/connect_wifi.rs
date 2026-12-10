use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::network::{ChangeKind, NetworkControl, PendingChange, Ssid, WifiPassword, WifiSecurity};

use super::list_wifi_networks::merge;
use super::{ChangeCoordinator, wifi_devices};

/// Use case: join a Wi-Fi network, guarded by a restore point.
#[derive(Clone)]
pub struct ConnectWifi {
    control: Arc<dyn NetworkControl>,
    changes: ChangeCoordinator,
}

opaque_debug!(ConnectWifi);

impl ConnectWifi {
    pub fn new(control: Arc<dyn NetworkControl>, changes: ChangeCoordinator) -> Self {
        Self { control, changes }
    }

    /// `password` empty or `None` means none. A saved network reuses its saved secret.
    pub async fn execute(
        &self,
        ssid: &str,
        password: Option<&str>,
        hidden: bool,
    ) -> Result<PendingChange, DomainError> {
        let ssid = Ssid::parse(ssid)?;
        let password = password
            .filter(|p| !p.is_empty())
            .map(WifiPassword::parse)
            .transpose()?;

        let reservation = self.changes.begin().await?;
        let snapshot = self.control.snapshot().await?;
        let devices = wifi_devices(&snapshot)?;
        if !snapshot.wifi_enabled {
            return Err(DomainError::Conflict("Wi-Fi is off; turn it on first".into()));
        }
        let password = if hidden {
            // Nothing to look up: the password decides the security.
            password
        } else {
            let networks = merge(self.control.wifi_networks().await?);
            let network = networks
                .iter()
                .find(|n| n.ssid == ssid)
                .ok_or_else(|| DomainError::NotFound("Wi-Fi network".into()))?;
            check_security(network.security, network.known, password)?
        };
        reservation
            .apply(
                ChangeKind::ConnectWifi,
                &devices,
                None,
                self.control.connect_wifi(&ssid, password.as_ref(), hidden),
            )
            .await
    }
}

/// The password to send for a visible network, or why it cannot be joined.
fn check_security(
    security: WifiSecurity,
    known: bool,
    password: Option<WifiPassword>,
) -> Result<Option<WifiPassword>, DomainError> {
    match security {
        WifiSecurity::Open => Ok(None),
        // A saved profile carries its own secret and settings.
        _ if known => Ok(password),
        WifiSecurity::Wep | WifiSecurity::Enterprise => Err(DomainError::Invalid(
            "WEP and enterprise (802.1X) networks are not supported".into(),
        )),
        WifiSecurity::WpaPersonal | WifiSecurity::Wpa3Personal => match password {
            Some(p) => Ok(Some(p)),
            None => Err(DomainError::Invalid("this network needs a password".into())),
        },
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::network::ROLLBACK_AFTER;
    use crate::network::fakes::{FakeNetwork, Fakes};

    fn uc(f: &Fakes) -> ConnectWifi {
        ConnectWifi::new(f.net.clone(), f.changes.clone())
    }

    #[tokio::test]
    async fn new_network_needs_password() {
        let f = Fakes::default();
        let err = uc(&f).execute("Vizinho", None, false).await.unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)));
        let err = uc(&f).execute("Vizinho", Some("short"), false).await.unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)));
        assert!(f.guard.log().is_empty());

        let pending = uc(&f)
            .execute("Vizinho", Some("long-enough"), false)
            .await
            .unwrap();
        assert_eq!(pending.kind, ChangeKind::ConnectWifi);
        assert_eq!(f.guard.log(), ["create wlan0 105"]);
        assert_eq!(f.net.calls(), ["connect Vizinho long-enough false"]);
        assert_eq!(
            pending.expires_at,
            lar_domain::auth::Clock::now(&*f.clock) + ROLLBACK_AFTER
        );
    }

    #[tokio::test]
    async fn open_network_ignores_password() {
        let f = Fakes::default();
        uc(&f).execute("Cafe", Some("ignored-pass"), false).await.unwrap();
        assert_eq!(f.net.calls(), ["connect Cafe - false"]);
    }

    #[tokio::test]
    async fn known_network_reuses_saved_secret() {
        let f = Fakes::default();
        uc(&f).execute("Casa", None, false).await.unwrap();
        assert_eq!(f.net.calls(), ["connect Casa - false"]);
    }

    #[tokio::test]
    async fn unsupported_and_missing_networks() {
        let f = Fakes::default();
        let err = uc(&f)
            .execute("Firma", Some("12345678"), false)
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)));
        let err = uc(&f)
            .execute("Nowhere", Some("12345678"), false)
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)));
        // Hidden networks are not looked up.
        uc(&f).execute("Nowhere", Some("12345678"), true).await.unwrap();
        assert_eq!(f.net.calls(), ["connect Nowhere 12345678 true"]);
    }

    #[tokio::test]
    async fn failed_change_rolls_back_and_frees_the_slot() {
        let f = Fakes::default();
        *f.net.fail.lock().unwrap() = true;
        assert!(uc(&f).execute("Casa", None, false).await.is_err());
        assert_eq!(f.guard.log(), ["create wlan0 105", "rollback /cp/1"]);
        *f.net.fail.lock().unwrap() = false;
        assert!(uc(&f).execute("Casa", None, false).await.is_ok());
    }

    #[tokio::test]
    async fn second_change_while_pending_conflicts() {
        let f = Fakes::default();
        uc(&f).execute("Casa", None, false).await.unwrap();
        let err = uc(&f).execute("Cafe", None, false).await.unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)));
        // Once the window passes, the stale change is rolled back and a new one may start.
        f.clock.advance(ROLLBACK_AFTER + Duration::from_secs(1));
        uc(&f).execute("Cafe", None, false).await.unwrap();
        assert_eq!(
            f.guard.log(),
            ["create wlan0 105", "rollback /cp/1", "create wlan0 105"]
        );
    }

    #[tokio::test]
    async fn second_change_while_applying_conflicts() {
        let hold = Arc::new(tokio::sync::Notify::new());
        let f = Fakes::with(FakeNetwork {
            hold: Some(hold.clone()),
            ..FakeNetwork::default()
        });
        let first = tokio::spawn({
            let uc = uc(&f);
            async move { uc.execute("Casa", None, false).await }
        });
        // Let the first change reach the network call and wait there.
        while f.guard.log().is_empty() {
            tokio::task::yield_now().await;
        }
        let err = uc(&f).execute("Cafe", None, false).await.unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)));
        hold.notify_one();
        assert!(first.await.unwrap().is_ok());
    }

    #[tokio::test]
    async fn cancelled_change_frees_the_slot() {
        let hold = Arc::new(tokio::sync::Notify::new());
        let f = Fakes::with(FakeNetwork {
            hold: Some(hold.clone()),
            ..FakeNetwork::default()
        });
        let stuck =
            tokio::time::timeout(Duration::from_millis(20), uc(&f).execute("Casa", None, false)).await;
        assert!(stuck.is_err(), "the change should still be waiting");
        hold.notify_one();
        assert!(uc(&f).execute("Cafe", None, false).await.is_ok());
    }

    #[tokio::test]
    async fn wifi_off_or_missing() {
        let f = Fakes::default();
        f.net.snapshot.lock().unwrap().wifi_enabled = false;
        let err = uc(&f).execute("Casa", None, false).await.unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)));

        let f = Fakes::default();
        f.net.snapshot.lock().unwrap().interfaces.pop();
        let err = uc(&f).execute("Casa", None, false).await.unwrap_err();
        assert!(matches!(err, DomainError::Unavailable(_)));
    }
}
