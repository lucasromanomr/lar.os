use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::UserRepository;
use lar_domain::shares::{Share, ShareSpec};

use super::SharesCoordinator;
use super::check_users::check_users;

/// Use case: share a folder of the files root on the network.
#[derive(Clone)]
pub struct CreateShare {
    shares: SharesCoordinator,
    users: Arc<dyn UserRepository>,
}

impl std::fmt::Debug for CreateShare {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateShare").finish_non_exhaustive()
    }
}

impl CreateShare {
    pub fn new(shares: SharesCoordinator, users: Arc<dyn UserRepository>) -> Self {
        Self { shares, users }
    }

    /// Checks everything (unique name, known users, existing folder, a file
    /// Samba accepts) before saving, so a refused share leaves no trace.
    pub async fn execute(&self, spec: ShareSpec) -> Result<Share, DomainError> {
        check_users(self.users.as_ref(), spec.users()).await?;
        let _guard = self.shares.lock().await;
        let store = self.shares.store();
        let current = store.list().await?;
        let time_machine = store.time_machine().await?;
        spec.name()
            .ensure_free(current.iter().map(|s| s.spec.name()).chain([time_machine.name()]))?;
        self.shares.check_folder(spec.path()).await?;

        let mut next: Vec<ShareSpec> = current.into_iter().map(|s| s.spec).collect();
        next.push(spec.clone());
        let prepared = self.shares.prepare(&next, &time_machine).await?;
        let share = store.insert(&spec).await?;
        self.shares.publish(prepared).await?;
        Ok(share)
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{World, spec};
    use super::*;

    #[tokio::test]
    async fn saves_renders_and_reloads() {
        let world = World::new();
        let create = CreateShare::new(world.coordinator(), world.users());
        let share = create.execute(spec("Media", "Media", &["lucas"])).await.unwrap();
        assert_eq!(share.spec.name().as_str(), "Media");
        assert_eq!(world.store.names(), ["Media"]);
        let installed = world.config.last_installed().unwrap();
        assert!(
            installed.contains("[Media]\n   path = /root/Media\n"),
            "{installed}"
        );
        assert_eq!(world.service.reloads(), 1);
    }

    #[tokio::test]
    async fn refuses_taken_names_without_case_including_time_machine() {
        let world = World::new();
        world.add_share("Media", "Media", &["lucas"]);
        let create = CreateShare::new(world.coordinator(), world.users());
        let err = create
            .execute(spec("MEDIA", "Docs", &["lucas"]))
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)), "{err:?}");
        let err = create
            .execute(spec("time machine", "Docs", &["lucas"]))
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)), "{err:?}");
        assert_eq!(world.store.names(), ["Media"]);
    }

    #[tokio::test]
    async fn refuses_unknown_users_and_missing_or_escaping_folders() {
        let world = World::new();
        let create = CreateShare::new(world.coordinator(), world.users());
        for (bad, why) in [
            (spec("A", "Media", &["ghost"]), "unknown user"),
            (spec("A", "Nope", &["lucas"]), "missing folder"),
            (spec("A", "Escape", &["lucas"]), "symlink out of the root"),
        ] {
            let err = create.execute(bad).await.unwrap_err();
            assert!(matches!(err, DomainError::Invalid(_)), "{why}: {err:?}");
        }
        assert!(world.store.names().is_empty());
        assert!(world.config.last_installed().is_none());
    }

    #[tokio::test]
    async fn a_file_samba_rejects_saves_nothing() {
        let world = World::new();
        world.config.reject_next();
        let create = CreateShare::new(world.coordinator(), world.users());
        let err = create
            .execute(spec("Media", "Media", &["lucas"]))
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)), "{err:?}");
        assert!(world.store.names().is_empty());
        assert!(world.config.last_installed().is_none());
    }

    #[tokio::test]
    async fn without_samba_saves_and_skips_the_file() {
        let world = World::without_samba();
        let create = CreateShare::new(world.coordinator(), world.users());
        create.execute(spec("Media", "Media", &["lucas"])).await.unwrap();
        assert_eq!(world.store.names(), ["Media"]);
        assert!(world.config.last_installed().is_none());
        assert_eq!(world.config.validations(), 0);
        assert_eq!(world.service.reloads(), 0);
    }

    #[tokio::test]
    async fn a_failed_reload_still_succeeds() {
        let world = World::new();
        world.service.fail_reload();
        let create = CreateShare::new(world.coordinator(), world.users());
        create.execute(spec("Media", "Media", &["lucas"])).await.unwrap();
        assert!(world.config.last_installed().is_some());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_creates_keep_file_and_database_in_step() {
        let world = World::new().slow();
        let create = CreateShare::new(world.coordinator(), world.users());
        let mut tasks = Vec::new();
        for i in 0..12 {
            let create = create.clone();
            // Every name twice: exactly one of each pair may win.
            let name = format!("Share{}", i % 6);
            tasks.push(tokio::spawn(async move {
                create.execute(spec(&name, "Media", &["lucas"])).await
            }));
        }
        let mut won = 0;
        for t in tasks {
            match t.await.unwrap() {
                Ok(_) => won += 1,
                Err(DomainError::Conflict(_)) => {}
                Err(e) => panic!("unexpected {e:?}"),
            }
        }
        assert_eq!(won, 6);
        assert_eq!(world.store.names().len(), 6);
        // The last file written is the render of everything saved.
        let installed = world.config.last_installed().unwrap();
        for i in 0..6 {
            assert!(installed.contains(&format!("[Share{i}]")), "{installed}");
        }
        assert_eq!(
            world.config.max_parallel(),
            1,
            "validate/install never overlapped"
        );
    }
}
