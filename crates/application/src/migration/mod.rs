mod adopt_app;
mod preview_migration;
mod run_migration;

#[cfg(test)]
mod fakes;

pub use adopt_app::AdoptApp;
pub use preview_migration::PreviewMigration;
pub use run_migration::RunMigration;

use lar_domain::DomainError;
use lar_domain::apps::AppRepository;
use lar_domain::auth::UserRepository;
use lar_domain::migration::Target;

/// What LarOS already has: an account or not, and its installed apps.
async fn current_target(users: &dyn UserRepository, apps: &dyn AppRepository) -> Result<Target, DomainError> {
    Ok(Target {
        has_account: users.any_exists().await?,
        installed_apps: apps.list().await?.into_iter().map(|a| a.id).collect(),
    })
}
