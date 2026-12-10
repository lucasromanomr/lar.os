use std::sync::Arc;
use std::time::Duration;

use lar_domain::DomainError;
use lar_domain::network::{ChangeKind, NetworkControl, NetworkSnapshot, PrimaryLink};

use super::ChangeCoordinator;

/// Interfaces, radio, the saved primary choice and the change awaiting confirmation.
#[derive(Debug, Clone)]
pub struct NetworkStatus {
    pub snapshot: NetworkSnapshot,
    pub primary: PrimaryLink,
    pub pending: Option<(ChangeKind, Duration)>,
}

/// Use case: what the network looks like now.
#[derive(Clone)]
pub struct GetNetworkStatus {
    control: Arc<dyn NetworkControl>,
    changes: ChangeCoordinator,
}

opaque_debug!(GetNetworkStatus);

impl GetNetworkStatus {
    pub fn new(control: Arc<dyn NetworkControl>, changes: ChangeCoordinator) -> Self {
        Self { control, changes }
    }

    pub async fn execute(&self) -> Result<NetworkStatus, DomainError> {
        let snapshot = self.control.snapshot().await?;
        let primary = self.changes.store().load().await?;
        Ok(NetworkStatus {
            snapshot,
            primary,
            pending: self.changes.pending(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::fakes::Fakes;
    use crate::network::{ROLLBACK_AFTER, SetWifiEnabled};

    #[tokio::test]
    async fn reports_pending_change_and_time_left() {
        let f = Fakes::default();
        let status = GetNetworkStatus::new(f.net.clone(), f.changes.clone());
        assert!(status.execute().await.unwrap().pending.is_none());

        SetWifiEnabled::new(f.net.clone(), f.changes.clone())
            .execute(true, lar_domain::network::RequestOrigin::default())
            .await
            .unwrap();
        f.clock.advance(Duration::from_secs(10));
        let got = status.execute().await.unwrap();
        assert_eq!(
            got.pending,
            Some((ChangeKind::WifiOn, ROLLBACK_AFTER - Duration::from_secs(10)))
        );
        assert_eq!(got.primary, PrimaryLink::Automatic);

        f.clock.advance(ROLLBACK_AFTER);
        assert!(status.execute().await.unwrap().pending.is_none());
    }
}
