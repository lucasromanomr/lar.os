use lar_domain::DomainError;
use lar_domain::backups::{PlanId, test_due};

use super::BackupDeps;
use super::start_backup::begin_backup;
use super::start_restore_test::begin_test;

/// What a look at the schedules started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Started {
    Backup(PlanId),
    RestoreTest(PlanId),
    Replica(PlanId),
}

/// Use case: start the first scheduled run that is owed, or else the first
/// monthly restore test that is owed. Called once a minute; at most one thing
/// runs at a time, so the rest waits for a later look.
#[derive(Debug, Clone)]
pub struct RunScheduled {
    deps: BackupDeps,
}

impl RunScheduled {
    pub fn new(deps: BackupDeps) -> Self {
        Self { deps }
    }

    pub async fn execute(&self) -> Result<Option<Started>, DomainError> {
        if self.deps.activity.is_busy() {
            return Ok(None);
        }
        let offset = self.deps.offset.offset().await?;
        let now = self.deps.clock.now();
        let plans = self.deps.plans.list().await?;
        for plan in &plans {
            let last = self.deps.runs.list(plan.id, 1).await?;
            let last_started = last.first().map(|r| r.started_at);
            if plan
                .settings
                .schedule
                .is_due(plan.schedule_since, last_started, now, offset)
            {
                begin_backup(&self.deps, plan.clone()).await?;
                return Ok(Some(Started::Backup(plan.id)));
            }
        }
        for plan in plans {
            if test_due(&plan, now) && !self.deps.runs.list(plan.id, 1).await?.is_empty() {
                let id = plan.id;
                begin_test(&self.deps, plan).await?;
                return Ok(Some(Started::RestoreTest(id)));
            }
        }
        if let Some(ports) = &self.deps.replica
            && let Some(id) = ports.store.due(now).await?
        {
            super::replica_delivery::dispatch(&self.deps, id, false).await?;
            return Ok(Some(Started::Replica(id)));
        }
        Ok(None)
    }
}
