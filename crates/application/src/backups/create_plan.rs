use lar_domain::DomainError;
use lar_domain::backups::{BackupPlan, BackupRepo, NewPlan, RepoOpening};

use super::BackupDeps;

/// Use case: save a new plan after creating or opening its repository.
#[derive(Debug, Clone)]
pub struct CreatePlan {
    deps: BackupDeps,
}

impl CreatePlan {
    pub fn new(deps: BackupDeps) -> Self {
        Self { deps }
    }

    /// The saved plan and whether its folder already held copies.
    pub async fn execute(&self, plan: NewPlan) -> Result<(BackupPlan, RepoOpening), DomainError> {
        plan.check()?;
        let taken = self
            .deps
            .plans
            .list()
            .await?
            .into_iter()
            .any(|p| p.folder == plan.folder);
        if taken {
            return Err(DomainError::conflict(
                "backup_folder_in_use",
                format!("another plan already writes to {}", plan.folder),
            ));
        }
        let opening = self
            .deps
            .engine
            .open_or_init(&BackupRepo {
                folder: plan.folder.clone(),
                password: plan.password.clone(),
            })
            .await?;
        let saved = self.deps.plans.insert(&plan, self.deps.clock.now()).await?;
        Ok((saved, opening))
    }
}
