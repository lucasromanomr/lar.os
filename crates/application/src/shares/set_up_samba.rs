use lar_domain::DomainError;
use lar_domain::shares::SambaSetup;

use super::SharesCoordinator;

/// Use case: make Samba serve LarOS's shares, on request ("Set up
/// automatically"). Writes LarOS's include file from the database, adds its
/// `include =` line to `smb.conf` when missing, and reloads (or restarts)
/// Samba. Safe to repeat: a second run only rewrites the include file and
/// reloads, which is also how a failed reload is retried.
#[derive(Debug, Clone)]
pub struct SetUpSamba {
    shares: SharesCoordinator,
}

impl SetUpSamba {
    pub fn new(shares: SharesCoordinator) -> Self {
        Self { shares }
    }

    /// Runs under the shares lock, so it never overlaps a share change or
    /// another setup. Without Samba this is `Unavailable`.
    pub async fn execute(&self) -> Result<SambaSetup, DomainError> {
        let _guard = self.shares.lock().await;
        let prepared = self.shares.prepare_saved().await?;
        self.shares.set_up_include(prepared).await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn adds_the_include_writes_our_file_and_reloads() {
        let world = World::new();
        world.config.set_included(false);
        world.add_share("Media", "Media", &["lucas"]);
        let setup = SetUpSamba::new(world.coordinator()).execute().await.unwrap();
        assert_eq!(
            setup,
            SambaSetup {
                changed: true,
                reloaded: true
            }
        );
        assert!(world.config.last_installed().unwrap().contains("[Media]"));
        assert_eq!(world.config.include_writes(), 1);
        assert_eq!(world.service.reloads(), 1);
        assert_eq!(world.service.restarts(), 0);
    }

    #[tokio::test]
    async fn already_set_up_changes_nothing_but_still_reloads() {
        let world = World::new();
        let setup = SetUpSamba::new(world.coordinator()).execute().await.unwrap();
        assert!(!setup.changed && setup.reloaded);
        assert_eq!(world.config.include_writes(), 0);
    }

    #[tokio::test]
    async fn restarts_samba_when_it_cannot_reload() {
        let world = World::new();
        world.config.set_included(false);
        world.service.fail_reload();
        let setup = SetUpSamba::new(world.coordinator()).execute().await.unwrap();
        assert!(setup.changed && setup.reloaded);
        assert_eq!(world.service.restarts(), 1);
        world.service.fail_restart();
        let setup = SetUpSamba::new(world.coordinator()).execute().await.unwrap();
        assert!(!setup.changed && !setup.reloaded, "{setup:?}");
    }

    #[tokio::test]
    async fn without_samba_is_unavailable() {
        let world = World::without_samba();
        let err = SetUpSamba::new(world.coordinator()).execute().await.unwrap_err();
        assert!(matches!(err, DomainError::Unavailable(_)), "{err:?}");
        assert_eq!(world.config.include_writes(), 0);
    }

    #[tokio::test]
    async fn a_refused_include_file_stops_before_smb_conf() {
        let world = World::new();
        world.config.set_included(false);
        world.config.reject_next();
        let err = SetUpSamba::new(world.coordinator()).execute().await.unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)), "{err:?}");
        assert_eq!(world.config.include_writes(), 0);
        assert!(world.config.last_installed().is_none());
    }

    #[tokio::test]
    async fn smb_conf_problems_come_back_as_errors() {
        let world = World::new();
        world.config.set_included(false);
        world.config.fail_include(true);
        let err = SetUpSamba::new(world.coordinator()).execute().await.unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)), "{err:?}");
        assert_eq!(world.service.reloads(), 0, "nothing to reload");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_setups_write_smb_conf_once() {
        let world = World::new().slow();
        world.config.set_included(false);
        let setup = SetUpSamba::new(world.coordinator());
        let tasks: Vec<_> = (0..8)
            .map(|_| {
                let setup = setup.clone();
                tokio::spawn(async move { setup.execute().await.unwrap() })
            })
            .collect();
        let mut changed = 0;
        for task in tasks {
            changed += usize::from(task.await.unwrap().changed);
        }
        assert_eq!(changed, 1);
        assert_eq!(world.config.include_writes(), 1);
        assert_eq!(world.config.max_parallel(), 1);
    }
}
