mod adopt_app;
mod preview_migration;
mod run_migration;

#[cfg(test)]
mod fakes;

pub use adopt_app::AdoptApp;
pub use preview_migration::PreviewMigration;
pub use run_migration::RunMigration;

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::AppRepository;
use lar_domain::auth::UserRepository;
use lar_domain::migration::Target;
use lar_domain::shares::ShareStore;

/// LarOS's side of a migration: what it already has, read to plan.
#[derive(Clone)]
pub struct LarSide {
    pub users: Arc<dyn UserRepository>,
    pub apps: Arc<dyn AppRepository>,
    pub shares: Arc<dyn ShareStore>,
    /// The Files root as an absolute, resolved path.
    pub files_root: String,
}

impl std::fmt::Debug for LarSide {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LarSide")
            .field("files_root", &self.files_root)
            .finish_non_exhaustive()
    }
}

impl LarSide {
    /// What LarOS already has: an account or not, apps, shares and where its files are.
    async fn target(&self) -> Result<Target, DomainError> {
        Ok(Target {
            has_account: self.users.any_exists().await?,
            installed_apps: self.apps.list().await?.into_iter().map(|a| a.id).collect(),
            shares: self
                .shares
                .list()
                .await?
                .into_iter()
                .map(|s| s.spec.name().clone())
                .collect(),
            files_root: self.files_root.clone(),
        })
    }
}
