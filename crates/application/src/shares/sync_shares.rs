use lar_domain::DomainError;
use lar_domain::shares::ShareSpec;

use super::SharesCoordinator;

/// Use case: rewrite Samba's include file from the database, as at start-up,
/// so the file matches what is saved even after an upgrade or a manual edit.
#[derive(Debug, Clone)]
pub struct SyncShares {
    shares: SharesCoordinator,
}

impl SyncShares {
    pub fn new(shares: SharesCoordinator) -> Self {
        Self { shares }
    }

    /// Does nothing without Samba; a missing shared folder is left out.
    pub async fn execute(&self) -> Result<(), DomainError> {
        let _guard = self.shares.lock().await;
        let store = self.shares.store();
        let specs: Vec<ShareSpec> = store.list().await?.into_iter().map(|s| s.spec).collect();
        let time_machine = store.time_machine().await?;
        let prepared = self.shares.prepare(&specs, &time_machine).await?;
        self.shares.publish(prepared).await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn writes_what_the_database_holds() {
        let world = World::new();
        world.add_share("Media", "Media", &["lucas"]);
        SyncShares::new(world.coordinator()).execute().await.unwrap();
        assert!(world.config.last_installed().unwrap().contains("[Media]"));
        assert_eq!(world.service.reloads(), 1);
    }

    #[tokio::test]
    async fn without_samba_does_nothing() {
        let world = World::without_samba();
        world.add_share("Media", "Media", &["lucas"]);
        SyncShares::new(world.coordinator()).execute().await.unwrap();
        assert!(world.config.last_installed().is_none());
    }
}
