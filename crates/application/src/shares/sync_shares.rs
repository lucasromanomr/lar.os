use lar_domain::DomainError;

use super::SharesCoordinator;

/// Use case: rewrite Samba's include file from the database, as at start-up,
/// so the file matches what is saved even after an upgrade or a manual edit.
/// With [`SyncShares::setting_up_samba`], it also adds the `include =` line to
/// `smb.conf` when it is missing, so installs and updates need no manual step.
#[derive(Debug, Clone)]
pub struct SyncShares {
    shares: SharesCoordinator,
    set_up_samba: bool,
}

impl SyncShares {
    pub fn new(shares: SharesCoordinator) -> Self {
        Self {
            shares,
            set_up_samba: false,
        }
    }

    /// Also adds the `include =` line to `smb.conf` when missing. Off in trial
    /// mode, where another system serves shares from the same `smb.conf`.
    pub fn setting_up_samba(mut self) -> Self {
        self.set_up_samba = true;
        self
    }

    /// Does nothing without Samba; a missing shared folder is left out.
    pub async fn execute(&self) -> Result<(), DomainError> {
        let _guard = self.shares.lock().await;
        let prepared = self.shares.prepare_saved().await?;
        if self.set_up_samba && self.shares.needs_include().await {
            let setup = self.shares.set_up_include(prepared).await?;
            if !setup.reloaded {
                tracing::warn!("smb.conf now includes LarOS's file, but Samba could not be reloaded");
            }
            return Ok(());
        }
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
    async fn sets_up_the_include_only_when_asked() {
        let world = World::new();
        world.config.set_included(false);
        SyncShares::new(world.coordinator()).execute().await.unwrap();
        assert_eq!(
            world.config.include_writes(),
            0,
            "plain sync never touches smb.conf"
        );
        SyncShares::new(world.coordinator())
            .setting_up_samba()
            .execute()
            .await
            .unwrap();
        assert_eq!(world.config.include_writes(), 1);
        assert_eq!(world.service.reloads(), 2);
        SyncShares::new(world.coordinator())
            .setting_up_samba()
            .execute()
            .await
            .unwrap();
        assert_eq!(world.config.include_writes(), 1, "already set up");
    }

    #[tokio::test]
    async fn a_failed_setup_is_reported() {
        let world = World::new();
        world.config.set_included(false);
        world.config.fail_include(true);
        let err = SyncShares::new(world.coordinator())
            .setting_up_samba()
            .execute()
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)), "{err:?}");
    }

    #[tokio::test]
    async fn without_samba_does_nothing() {
        let world = World::without_samba();
        world.add_share("Media", "Media", &["lucas"]);
        world.config.set_included(false);
        SyncShares::new(world.coordinator())
            .setting_up_samba()
            .execute()
            .await
            .unwrap();
        assert!(world.config.last_installed().is_none());
        assert_eq!(world.config.include_writes(), 0);
    }
}
