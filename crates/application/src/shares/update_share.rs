use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::UserRepository;
use lar_domain::shares::{Share, ShareId, SharePatch, ShareSpec};

use super::SharesCoordinator;
use super::check_users::check_users;

/// Use case: change some fields of a share.
#[derive(Clone)]
pub struct UpdateShare {
    shares: SharesCoordinator,
    users: Arc<dyn UserRepository>,
}

impl std::fmt::Debug for UpdateShare {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateShare").finish_non_exhaustive()
    }
}

impl UpdateShare {
    pub fn new(shares: SharesCoordinator, users: Arc<dyn UserRepository>) -> Self {
        Self { shares, users }
    }

    /// Same checks as creating, on the share as it would be after the patch.
    /// The folder is checked again only when the patch moves it.
    pub async fn execute(&self, id: ShareId, patch: SharePatch) -> Result<Share, DomainError> {
        if let Some(users) = &patch.users {
            check_users(self.users.as_ref(), users).await?;
        }
        let moves = patch.path.is_some();
        let _guard = self.shares.lock().await;
        let store = self.shares.store();
        let current = store.list().await?;
        let time_machine = store.time_machine().await?;
        let existing = current
            .iter()
            .find(|s| s.id == id)
            .ok_or_else(|| DomainError::NotFound(format!("share {}", id.0)))?;
        let spec = patch.apply_to(&existing.spec)?;
        spec.name().ensure_free(
            current
                .iter()
                .filter(|s| s.id != id)
                .map(|s| s.spec.name())
                .chain([time_machine.name()]),
        )?;
        if moves {
            self.shares.check_folder(spec.path()).await?;
        }

        let next: Vec<ShareSpec> = current
            .iter()
            .map(|s| if s.id == id { spec.clone() } else { s.spec.clone() })
            .collect();
        let prepared = self.shares.prepare(&next, &time_machine).await?;
        let share = Share { id, spec };
        store.update(&share).await?;
        self.shares.publish(prepared).await?;
        Ok(share)
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::files::RelativePath;
    use lar_domain::shares::ShareName;

    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn changes_only_the_fields_sent() {
        let world = World::new();
        let id = world.add_share("Media", "Media", &["lucas"]);
        world.add_share("Docs", "Docs", &["lucas"]);
        let update = UpdateShare::new(world.coordinator(), world.users());
        let share = update
            .execute(
                id,
                SharePatch {
                    read_only: Some(true),
                    name: Some(ShareName::parse("media").unwrap()),
                    ..SharePatch::default()
                },
            )
            .await
            .unwrap();
        assert!(share.spec.read_only());
        assert_eq!(
            share.spec.name().as_str(),
            "media",
            "renaming to itself in another case is fine"
        );
        assert!(world.config.last_installed().unwrap().contains("[media]"));
    }

    #[tokio::test]
    async fn unknown_id_taken_name_and_missing_folder() {
        let world = World::new();
        let id = world.add_share("Media", "Media", &["lucas"]);
        world.add_share("Docs", "Docs", &["lucas"]);
        let update = UpdateShare::new(world.coordinator(), world.users());

        let err = update
            .execute(ShareId(99), SharePatch::default())
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)), "{err:?}");

        let rename = SharePatch {
            name: Some(ShareName::parse("DOCS").unwrap()),
            ..SharePatch::default()
        };
        let err = update.execute(id, rename).await.unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)), "{err:?}");

        let moved = SharePatch {
            path: Some(RelativePath::parse("Nope").unwrap()),
            ..SharePatch::default()
        };
        let err = update.execute(id, moved).await.unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)), "{err:?}");
        assert_eq!(world.store.names(), ["Docs", "Media"]);
    }
}
