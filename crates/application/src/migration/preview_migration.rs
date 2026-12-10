use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::UserRepository;
use lar_domain::migration::{MigrationPlan, MigrationSource, Target};

/// Use case: show what a migration would do, without changing anything.
#[derive(Clone)]
pub struct PreviewMigration {
    source: Arc<dyn MigrationSource>,
    users: Arc<dyn UserRepository>,
}

impl std::fmt::Debug for PreviewMigration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreviewMigration").finish_non_exhaustive()
    }
}

impl PreviewMigration {
    pub fn new(source: Arc<dyn MigrationSource>, users: Arc<dyn UserRepository>) -> Self {
        Self { source, users }
    }

    pub async fn execute(&self) -> Result<MigrationPlan, DomainError> {
        let snapshot = self.source.read().await?;
        let target = Target {
            has_account: self.users.any_exists().await?,
        };
        Ok(MigrationPlan::build(self.source.kind(), &snapshot, target))
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::migration::{Action, ItemKind};

    use super::*;
    use crate::migration::fakes::{FixedSource, MemoryUsers, snapshot_with};

    #[tokio::test]
    async fn plans_without_writing() {
        let users = Arc::new(MemoryUsers::default());
        let plan = PreviewMigration::new(Arc::new(FixedSource(snapshot_with("lucas"))), users.clone())
            .execute()
            .await
            .unwrap();
        let account = plan.items.iter().find(|i| i.kind == ItemKind::Account).unwrap();
        assert_eq!(account.action, Action::Import);
        assert!(!users.any_exists().await.unwrap());
    }
}
