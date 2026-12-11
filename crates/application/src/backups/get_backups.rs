use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::backups::{BackupPlan, BackupRun, PlanId};
use time::OffsetDateTime;

use super::{BackupDeps, RestoreStatus};

/// A plan and its newest run.
#[derive(Debug, Clone)]
pub struct PlanOverview {
    pub plan: BackupPlan,
    pub last_run: Option<BackupRun>,
    /// When the schedule runs it next; `None` when off.
    pub next_run: Option<SystemTime>,
}

/// What the Backups page opens with.
#[derive(Debug, Clone)]
pub struct BackupsOverview {
    /// restic is installed.
    pub available: bool,
    pub busy: bool,
    pub plans: Vec<PlanOverview>,
    pub restore: Option<RestoreStatus>,
    /// The plan whose restore test is running.
    pub testing: Option<PlanId>,
}

/// Use case: read the feature's state.
#[derive(Debug, Clone)]
pub struct GetBackups {
    deps: BackupDeps,
}

impl GetBackups {
    pub fn new(deps: BackupDeps) -> Self {
        Self { deps }
    }

    pub async fn execute(&self) -> Result<BackupsOverview, DomainError> {
        // Without the time zone the page still opens, only without next runs.
        let offset = self.deps.offset.offset().await.ok();
        let now = OffsetDateTime::from(self.deps.clock.now());
        let mut plans = Vec::new();
        for plan in self.deps.plans.list().await? {
            let last_run = self.deps.runs.list(plan.id, 1).await?.into_iter().next();
            let next_run = offset
                .and_then(|o| plan.settings.schedule.next_occurrence(now, o))
                .map(SystemTime::from);
            plans.push(PlanOverview {
                plan,
                last_run,
                next_run,
            });
        }
        Ok(BackupsOverview {
            available: self.deps.engine.available().await,
            busy: self.deps.activity.is_busy(),
            plans,
            restore: self.deps.activity.restore(),
            testing: self.deps.activity.testing(),
        })
    }
}
