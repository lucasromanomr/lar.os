use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::network::{ChangeKind, InterfaceName, LinkState, NetworkControl, PendingChange, PrimaryLink};

use super::ChangeCoordinator;

/// Use case: choose which link carries the default route. Saved only once confirmed.
#[derive(Clone)]
pub struct SetPrimaryLink {
    control: Arc<dyn NetworkControl>,
    changes: ChangeCoordinator,
}

opaque_debug!(SetPrimaryLink);

impl SetPrimaryLink {
    pub fn new(control: Arc<dyn NetworkControl>, changes: ChangeCoordinator) -> Self {
        Self { control, changes }
    }

    /// `None` goes back to the profiles' own metrics.
    pub async fn execute(&self, interface: Option<&str>) -> Result<PendingChange, DomainError> {
        let link = match interface {
            None => PrimaryLink::Automatic,
            Some(name) => PrimaryLink::Interface(InterfaceName::parse(name)?),
        };
        let reservation = self.changes.begin().await?;
        let snapshot = self.control.snapshot().await?;
        if let PrimaryLink::Interface(name) = &link {
            let usable = snapshot.find(name).is_some_and(|i| i.has_default_route());
            if !usable {
                return Err(DomainError::Invalid(format!(
                    "{name} is not connected with a gateway, so it cannot be the primary link"
                )));
            }
        }
        // Every active link may get a new metric.
        let devices: Vec<_> = snapshot
            .interfaces
            .iter()
            .filter(|i| i.state == LinkState::Connected)
            .map(|i| i.name.clone())
            .collect();
        reservation
            .apply(
                ChangeKind::SetPrimary,
                &devices,
                Some(link.clone()),
                self.control.apply_primary(&link),
            )
            .await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::network::PrimaryLinkStore;

    use super::*;
    use crate::network::ConfirmChange;
    use crate::network::fakes::Fakes;

    #[tokio::test]
    async fn applies_now_and_saves_only_on_confirm() {
        let f = Fakes::default();
        let uc = SetPrimaryLink::new(f.net.clone(), f.changes.clone());
        let pending = uc.execute(Some("wlan0")).await.unwrap();
        assert_eq!(f.net.calls(), ["primary wlan0"]);
        assert_eq!(f.guard.log(), ["create eth0,wlan0 105"]);
        assert_eq!(f.store.load().await.unwrap(), PrimaryLink::Automatic);

        ConfirmChange::new(f.changes.clone())
            .execute(&pending.token.to_hex())
            .await
            .unwrap();
        assert_eq!(
            f.store.load().await.unwrap(),
            PrimaryLink::Interface(InterfaceName::parse("wlan0").unwrap())
        );
    }

    #[tokio::test]
    async fn rejects_link_without_gateway() {
        let f = Fakes::default();
        f.net.snapshot.lock().unwrap().interfaces[1].gateway = None;
        let uc = SetPrimaryLink::new(f.net.clone(), f.changes.clone());
        for name in ["wlan0", "eth9", "bad/name"] {
            assert!(matches!(
                uc.execute(Some(name)).await.unwrap_err(),
                DomainError::Invalid(_)
            ));
        }
        assert!(uc.execute(None).await.is_ok());
        assert_eq!(f.net.calls(), ["primary auto"]);
    }
}
