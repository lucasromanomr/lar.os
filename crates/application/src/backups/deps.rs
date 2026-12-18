use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppRepository, ContainerEngine, TaskRunner};
use lar_domain::auth::Clock;
use lar_domain::backups::{BackupEngine, BackupPlan, BackupRepo, BackupSources, PlanId, PlanStore, RunStore};
use lar_domain::notifications::Notifier;
use lar_domain::power::LocalOffset;

use super::Activity;

/// The ports every backups use case draws from.
#[derive(Clone)]
pub struct BackupDeps {
    pub plans: Arc<dyn PlanStore>,
    pub runs: Arc<dyn RunStore>,
    pub engine: Arc<dyn BackupEngine>,
    pub sources: Arc<dyn BackupSources>,
    pub apps: Arc<dyn AppRepository>,
    pub containers: Arc<dyn ContainerEngine>,
    pub tasks: Arc<dyn TaskRunner>,
    pub clock: Arc<dyn Clock>,
    pub activity: Arc<Activity>,
    /// Optional delivery to the configured Drive repository.
    pub replica: Option<super::ReplicaPorts>,
    /// Failed transfers, runs and restore tests are reported here.
    pub notifier: Arc<dyn Notifier>,
    /// The server's time zone, for schedules.
    pub offset: Arc<dyn LocalOffset>,
}

impl std::fmt::Debug for BackupDeps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BackupDeps").finish_non_exhaustive()
    }
}

impl BackupDeps {
    /// Reserve the same exclusive slot as a plan run for a single app recovery point.
    pub fn reserve(&self) -> Result<super::BusyGuard, DomainError> {
        Activity::claim(&self.activity)
    }

    /// A saved plan's repository. The password never leaves the application layer.
    pub async fn repository(&self, plan: PlanId) -> Result<BackupRepo, DomainError> {
        Ok(repo_of(&self.plan(plan).await?))
    }

    /// The plan, or `NotFound`.
    pub(super) async fn plan(&self, id: PlanId) -> Result<BackupPlan, DomainError> {
        self.plans
            .get(id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("backup plan {}", id.0)))
    }
}

/// The repository a plan writes to.
pub(super) fn repo_of(plan: &BackupPlan) -> BackupRepo {
    BackupRepo {
        folder: plan.folder.clone(),
        password: plan.password.clone(),
    }
}
