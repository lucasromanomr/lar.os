use lar_domain::DomainError;
use lar_domain::shares::{ShareId, ShareSpec};

use super::SharesCoordinator;

/// Use case: stop sharing a folder. The folder and its files stay.
#[derive(Debug, Clone)]
pub struct DeleteShare {
    shares: SharesCoordinator,
}

impl DeleteShare {
    pub fn new(shares: SharesCoordinator) -> Self {
        Self { shares }
    }

    pub async fn execute(&self, id: ShareId) -> Result<(), DomainError> {
        let _guard = self.shares.lock().await;
        let store = self.shares.store();
        let current = store.list().await?;
        if !current.iter().any(|s| s.id == id) {
            return Err(DomainError::NotFound(format!("share {}", id.0)));
        }
        let time_machine = store.time_machine().await?;
        let next: Vec<ShareSpec> = current
            .into_iter()
            .filter(|s| s.id != id)
            .map(|s| s.spec)
            .collect();
        let prepared = self.shares.prepare(&next, &time_machine).await?;
        store.delete(id).await?;
        self.shares.publish(prepared).await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn removes_from_database_and_file() {
        let world = World::new();
        let id = world.add_share("Media", "Media", &["lucas"]);
        world.add_share("Docs", "Docs", &["lucas"]);
        DeleteShare::new(world.coordinator()).execute(id).await.unwrap();
        assert_eq!(world.store.names(), ["Docs"]);
        let installed = world.config.last_installed().unwrap();
        assert!(!installed.contains("[Media]") && installed.contains("[Docs]"));
    }

    #[tokio::test]
    async fn closes_connections_to_the_removed_share_only() {
        let world = World::new();
        let id = world.add_share("Media", "Media", &["lucas"]);
        world.add_share("Docs", "Docs", &["lucas"]);
        crate::shares::SyncShares::new(world.coordinator())
            .execute()
            .await
            .unwrap();
        DeleteShare::new(world.coordinator()).execute(id).await.unwrap();
        assert_eq!(world.service.closed(), ["Media"]);
    }

    #[tokio::test]
    async fn a_failed_write_is_repaired_by_the_next_request() {
        let world = World::new();
        let id = world.add_share("Media", "Media", &["lucas"]);
        crate::shares::SyncShares::new(world.coordinator())
            .execute()
            .await
            .unwrap();
        let delete = DeleteShare::new(world.coordinator());
        world.config.fail_install(true);
        assert!(delete.execute(id).await.is_err());
        assert!(world.config.last_installed().unwrap().contains("[Media]"));
        world.config.fail_install(false);
        // The retry finds the share gone, but the file is rewritten first.
        assert!(matches!(delete.execute(id).await, Err(DomainError::NotFound(_))));
        assert!(!world.config.last_installed().unwrap().contains("[Media]"));
    }

    #[tokio::test]
    async fn unknown_id_is_not_found() {
        let world = World::new();
        let err = DeleteShare::new(world.coordinator())
            .execute(ShareId(7))
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)), "{err:?}");
    }

    #[tokio::test]
    async fn a_share_whose_folder_vanished_does_not_block_deleting_another() {
        let world = World::new();
        world.add_share("Gone", "Vanished", &["lucas"]);
        let id = world.add_share("Docs", "Docs", &["lucas"]);
        DeleteShare::new(world.coordinator()).execute(id).await.unwrap();
        assert!(!world.config.last_installed().unwrap().contains("[Gone]"));
    }
}
