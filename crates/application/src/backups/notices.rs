//! What the backups feature reports to the notification center. Wording lives
//! in the UI catalogs as `notifications.event.<camelCode>.*`.

use lar_domain::backups::{BackupPlan, BackupRun, ItemOutcome, RestoreTest, TestOutcome};
use lar_domain::notifications::{Category, Level, NewNotification};

use super::BackupDeps;

/// Reports a run that ended with failed items.
pub(super) async fn run_failed(deps: &BackupDeps, plan: &BackupPlan, run: &BackupRun) {
    let failed = run
        .items
        .iter()
        .filter(|i| matches!(i.outcome, ItemOutcome::Failed { .. }))
        .count();
    let notice = NewNotification::new(
        Category::Backup,
        Level::Warning,
        "backup_failed",
        format!(
            "backup plan {:?}: {failed} of {} items failed",
            plan.settings.name,
            run.items.len()
        ),
    )
    .with("plan", &plan.settings.name)
    .with("failed", failed)
    .with("total", run.items.len());
    deps.notifier.notify(notice).await;
}

/// Reports a restore test that found a problem.
pub(super) async fn test_failed(deps: &BackupDeps, plan: &BackupPlan, test: &RestoreTest) {
    let TestOutcome::Failed { code } = &test.outcome else {
        return;
    };
    let notice = NewNotification::new(
        Category::Backup,
        Level::Warning,
        "backup_test_failed",
        format!(
            "restore test of backup plan {:?} failed: {code}",
            plan.settings.name
        ),
    )
    .with("plan", &plan.settings.name)
    .with("reason", code);
    deps.notifier.notify(notice).await;
}
