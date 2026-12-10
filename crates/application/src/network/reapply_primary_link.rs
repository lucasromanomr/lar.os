use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::network::{NetworkControl, PrimaryLink};

use super::ChangeCoordinator;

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

    /// `Ok(false)` when skipped: nothing saved, or a change is running or pending
    /// (its confirmation or rollback decides).
    pub async fn execute(&self) -> Result<bool, DomainError> {
        let _reservation = match self.changes.begin().await {
            Ok(r) => r,
            Err(DomainError::Conflict(_)) => return Ok(false),
            Err(e) => return Err(e),
        };
        let link = self.changes.store().load().await?;
        if link == PrimaryLink::Automatic {
            // The profiles' own metrics already apply after a restart.
            return Ok(false);
        }
        self.control.apply_primary(&link).await?;
        Ok(true)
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
        assert!(!uc.execute().await.unwrap());
        assert!(f.net.calls().is_empty());

        let wlan = PrimaryLink::Interface(InterfaceName::parse("wlan0").unwrap());
        f.store.save(&wlan).await.unwrap();
        assert!(uc.execute().await.unwrap());
        assert_eq!(f.net.calls(), ["primary wlan0"]);

        SetWifiEnabled::new(f.net.clone(), f.changes.clone())
            .execute(true)
            .await
            .unwrap();
        assert!(!uc.execute().await.unwrap());
        assert_eq!(f.net.calls(), ["primary wlan0", "wifi true"]);
    }
}
