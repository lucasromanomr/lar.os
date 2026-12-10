use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::{UserRepository, Username};
use lar_domain::migration::{Action, ItemKind, MigrationPlan, MigrationSource, Note, Target};

/// Use case: bring over everything the plan marks `Import`, and report what was done.
#[derive(Clone)]
pub struct RunMigration {
    source: Arc<dyn MigrationSource>,
    users: Arc<dyn UserRepository>,
}

impl std::fmt::Debug for RunMigration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RunMigration").finish_non_exhaustive()
    }
}

impl RunMigration {
    pub fn new(source: Arc<dyn MigrationSource>, users: Arc<dyn UserRepository>) -> Self {
        Self { source, users }
    }

    pub async fn execute(&self) -> Result<MigrationPlan, DomainError> {
        let snapshot = self.source.read().await?;
        let target = Target {
            has_account: self.users.any_exists().await?,
        };
        let mut plan = MigrationPlan::build(self.source.kind(), &snapshot, target);

        // The plan marks at most the first account `Import`, and only with a readable hash.
        let item = plan
            .items
            .iter_mut()
            .find(|i| i.kind == ItemKind::Account && i.action == Action::Import);
        let account = snapshot.accounts.first();
        if let (Some(item), Some(account)) = (item, account)
            && let Some(hash) = &account.password_hash
        {
            let username = Username::parse(&account.username)?;
            match self.users.create_first(&username, hash).await {
                Ok(_) => (item.action, item.note) = (Action::Done, None),
                // Someone finished first-run setup in between: the account they made stays.
                Err(DomainError::Conflict(_)) => {
                    (item.action, item.note) = (Action::Skip, Some(Note::AccountExists));
                }
                Err(e) => return Err(e),
            }
        }
        Ok(plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::migration::fakes::{FixedSource, MemoryUsers, snapshot_with};

    fn run(users: Arc<MemoryUsers>) -> RunMigration {
        RunMigration::new(Arc::new(FixedSource(snapshot_with("Lucas"))), users)
    }

    #[tokio::test]
    async fn creates_the_account_with_the_old_password_hash() {
        let users = Arc::new(MemoryUsers::default());
        let plan = run(users.clone()).execute().await.unwrap();
        let item = plan.items.iter().find(|i| i.kind == ItemKind::Account).unwrap();
        assert_eq!(item.action, Action::Done);
        let stored = users
            .find_credentials(&Username::parse("lucas").unwrap())
            .await
            .unwrap()
            .unwrap();
        assert!(stored.password_hash.starts_with("$scrypt$"));
    }

    #[tokio::test]
    async fn running_twice_does_not_duplicate() {
        let users = Arc::new(MemoryUsers::default());
        run(users.clone()).execute().await.unwrap();
        let plan = run(users.clone()).execute().await.unwrap();
        let item = plan.items.iter().find(|i| i.kind == ItemKind::Account).unwrap();
        assert_eq!(item.note, Some(Note::AccountExists));
        assert_eq!(users.0.lock().unwrap().len(), 1);
    }
}
