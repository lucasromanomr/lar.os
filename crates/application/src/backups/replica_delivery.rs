//! Process the durable queue while holding the backup reservation. Let other plans
//! and restores have a turn between batches.

use super::{Activity, BackupDeps, ReplicaPorts, deps::repo_of};
use lar_domain::{
    DomainError,
    backups::{BackupPlan, PlanId, ReplicaStatus},
    notifications::{Category, Level, NewNotification},
};
use std::time::Duration;

const BATCH: u32 = 4;
const RETRY: Duration = Duration::from_secs(30 * 60);

/// Resume from the schedule loop or an explicit request, never racing retention.
pub(super) async fn dispatch(deps: &BackupDeps, id: PlanId, manual: bool) -> Result<(), DomainError> {
    let busy = Activity::claim(&deps.activity)?;
    let plan = deps.plan(id).await?;
    let ports = deps
        .replica
        .clone()
        .ok_or(DomainError::Unavailable("backup replica"))?;
    let Some(state) = ports.store.status(id).await? else {
        return Err(DomainError::NotFound("backup replica".into()));
    };
    if state.pending == 0 || (!manual && state.retry_at.is_some_and(|time| time > deps.clock.now())) {
        return Ok(());
    }
    let task = deps.clone();
    deps.activity.set_sending(id);
    deps.tasks.spawn(Box::pin(async move {
        let _busy = busy;
        deliver(&task, &ports, &plan, state).await;
    }));
    Ok(())
}

/// The caller still owns the local run's reservation.
pub(super) async fn after_local_run(deps: &BackupDeps, plan: &BackupPlan) {
    let Some(ports) = &deps.replica else { return };
    match ports.store.status(plan.id).await {
        Ok(Some(state))
            if state.pending > 0 && state.retry_at.is_none_or(|time| time <= deps.clock.now()) =>
        {
            deps.activity.set_sending(plan.id);
            deliver(deps, ports, plan, state).await;
        }
        Err(e) => tracing::warn!(plan=plan.id.0,error=%e,"could not read backup delivery queue"),
        _ => {}
    }
}

async fn deliver(deps: &BackupDeps, ports: &ReplicaPorts, plan: &BackupPlan, state: ReplicaStatus) {
    let already_reported = state.retry_at.is_some();
    let result = transfer(deps, ports, plan, state).await;
    if let Err(e) = result {
        tracing::warn!(plan = plan.id.0, code = e.code(), "backup delivery interrupted");
        if let Err(error) = ports.store.defer(plan.id, deps.clock.now() + RETRY).await {
            tracing::warn!(plan=plan.id.0,error=%error,"could not defer backup delivery");
        }
        if !already_reported {
            notice(deps, plan, "backup_replica_failed").await;
        }
    }
}

async fn notice(deps: &BackupDeps, plan: &BackupPlan, code: &'static str) {
    let message = NewNotification::new(
        Category::Backup,
        Level::Warning,
        code,
        format!("Check Drive backup for plan {:?}", plan.settings.name),
    )
    .with("plan", &plan.settings.name);
    deps.notifier.notify(message).await;
}

async fn transfer(
    deps: &BackupDeps,
    ports: &ReplicaPorts,
    plan: &BackupPlan,
    mut state: ReplicaStatus,
) -> Result<(), DomainError> {
    let repo = repo_of(plan);
    let copies = deps.engine.snapshots(&repo).await?;
    for _ in 0..state.pending.min(BATCH) {
        let Some(id) = ports.store.next(plan.id).await? else {
            break;
        };
        let mut matches = copies.iter().filter(|s| s.id.as_str().starts_with(id.as_str()));
        let sent = if let Some(snapshot) = matches.next() {
            if matches.next().is_some() {
                return Err(DomainError::Conflict("ambiguous backup snapshot".into()));
            }
            ports.target.send(&repo, &snapshot.id, &state).await?;
            state.last_sent = Some(deps.clock.now());
            state.last_sent
        } else {
            // Local retention is independent. Never substitute another snapshot.
            if state.missed == 0 {
                notice(deps, plan, "backup_replica_expired").await;
            }
            state.missed = state.missed.saturating_add(1);
            None
        };
        ports.store.complete(plan.id, &id, sent).await?;
        state.pending -= 1;
    }
    Ok(())
}
