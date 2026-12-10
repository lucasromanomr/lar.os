use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::network::{NetworkControl, PrimaryLink};

use super::ChangeCoordinator;

/// What one re-apply did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reapplied {
    /// The saved choice is in force again.
    Applied,
    /// Nothing to do: the choice is automatic.
    NothingSaved,
    /// A change is running or waiting for confirmation; try again once it ends,
    /// or a reconnect seen meanwhile keeps the profile's metric.
    Busy,
}

/// Use case: put the saved primary-link choice back after a restart or a
/// reconnect, since it lives only in the running connections.
#[derive(Clone)]
pub struct ReapplyPrimaryLink {
    control: Arc<dyn NetworkControl>,
    changes: ChangeCoordinator,
}

opaque_debug!(ReapplyPrimaryLink);

impl ReapplyPrimaryLink {
    pub fn new(control: Arc<dyn NetworkControl>, changes: ChangeCoordinator) -> Self {
        Self { control, changes }
    }

    pub async fn execute(&self) -> Result<Reapplied, DomainError> {
        let _reservation = match self.changes.begin().await {
            Ok(r) => r,
            Err(DomainError::Conflict(_)) => return Ok(Reapplied::Busy),
            Err(e) => return Err(e),
        };
        let link = self.changes.store().load().await?;
        if link == PrimaryLink::Automatic {
            // The profiles' own metrics already apply after a restart.
            return Ok(Reapplied::NothingSaved);
        }
        self.control.apply_primary(&link).await?;
        Ok(Reapplied::Applied)
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::network::{InterfaceName, PrimaryLinkStore};

    use super::*;
    use crate::network::SetWifiEnabled;
    use crate::network::fakes::Fakes;

    #[tokio::test]
    async fn reapplies_saved_choice_unless_busy() {
        let f = Fakes::default();
        let uc = ReapplyPrimaryLink::new(f.net.clone(), f.changes.clone());
        assert_eq!(uc.execute().await.unwrap(), Reapplied::NothingSaved);
        assert!(f.net.calls().is_empty());

        let wlan = PrimaryLink::Interface(InterfaceName::parse("wlan0").unwrap());
        f.store.save(&wlan).await.unwrap();
        assert_eq!(uc.execute().await.unwrap(), Reapplied::Applied);
        assert_eq!(f.net.calls(), ["primary wlan0"]);

        SetWifiEnabled::new(f.net.clone(), f.changes.clone())
            .execute(true, lar_domain::network::RequestOrigin::default())
            .await
            .unwrap();
        assert_eq!(uc.execute().await.unwrap(), Reapplied::Busy);
        assert_eq!(f.net.calls(), ["primary wlan0", "wifi true"]);
    }
}
