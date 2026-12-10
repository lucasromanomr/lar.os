use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::UserRepository;
use lar_domain::shares::{ShareSpec, TimeMachine};

use super::SharesCoordinator;
use super::check_users::check_users;

/// Use case: turn the Time Machine destination on or off, or change it.
#[derive(Clone)]
pub struct SetTimeMachine {
    shares: SharesCoordinator,
    users: Arc<dyn UserRepository>,
}

impl std::fmt::Debug for SetTimeMachine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetTimeMachine").finish_non_exhaustive()
    }
}

impl SetTimeMachine {
    pub fn new(shares: SharesCoordinator, users: Arc<dyn UserRepository>) -> Self {
        Self { shares, users }
    }

    /// The name must not clash with a share; when enabled, the folder must exist.
    pub async fn execute(&self, time_machine: TimeMachine) -> Result<TimeMachine, DomainError> {
        check_users(self.users.as_ref(), time_machine.users()).await?;
        let _guard = self.shares.lock().await;
        let store = self.shares.store();
        let current = store.list().await?;
        time_machine
            .name()
            .ensure_free(current.iter().map(|s| s.spec.name()))?;
        if time_machine.enabled() {
            self.shares.check_time_machine_folder(time_machine.path()).await?;
        }
        let specs: Vec<ShareSpec> = current.into_iter().map(|s| s.spec).collect();
        let prepared = self.shares.prepare(&specs, &time_machine).await?;
        store.save_time_machine(&time_machine).await?;
        self.shares.publish(prepared).await?;
        Ok(time_machine)
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::auth::Username;
    use lar_domain::files::RelativePath;
    use lar_domain::shares::ShareName;

    use super::super::fakes::World;
    use super::*;

    fn tm(enabled: bool, name: &str, path: &str) -> TimeMachine {
        TimeMachine::new(
            enabled,
            ShareName::parse(name).unwrap(),
            RelativePath::parse(path).unwrap(),
            Some(300),
            vec![Username::parse("lucas").unwrap()],
        )
        .unwrap()
    }

    #[tokio::test]
    async fn enabling_renders_the_time_machine_share() {
        let world = World::new();
        let set = SetTimeMachine::new(world.coordinator(), world.users());
        set.execute(tm(true, "Backups", "TimeMachine")).await.unwrap();
        assert_eq!(world.store.time_machine_now(), tm(true, "Backups", "TimeMachine"));
        let installed = world.config.last_installed().unwrap();
        assert!(installed.contains("[Backups]"));
        assert!(installed.contains("fruit:time machine max size = 300G"));

        set.execute(tm(false, "Backups", "TimeMachine")).await.unwrap();
        assert!(!world.config.last_installed().unwrap().contains("[Backups]"));
    }

    #[tokio::test]
    async fn name_clash_and_missing_folder() {
        let world = World::new();
        world.add_share("Media", "Media", &["lucas"]);
        let set = SetTimeMachine::new(world.coordinator(), world.users());
        let err = set.execute(tm(true, "media", "TimeMachine")).await.unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)), "{err:?}");
        let err = set.execute(tm(true, "Backups", "Nope")).await.unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)), "{err:?}");
        // Disabled, the folder may not exist yet.
        set.execute(tm(false, "Backups", "Nope")).await.unwrap();
        assert_eq!(world.store.time_machine_now(), tm(false, "Backups", "Nope"));
    }

    #[tokio::test]
    async fn refuses_a_folder_that_leads_to_the_files_root() {
        let world = World::new();
        let set = SetTimeMachine::new(world.coordinator(), world.users());
        let err = set.execute(tm(true, "Backups", "RootLink")).await.unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)), "{err:?}");
        // A saved one is left out of the file instead.
        let prepared = world
            .coordinator()
            .prepare(&[], &tm(true, "Backups", "RootLink"))
            .await
            .unwrap();
        assert!(!format!("{prepared:?}").contains("[Backups]"));
    }
}
