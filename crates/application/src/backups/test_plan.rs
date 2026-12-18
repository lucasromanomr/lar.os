//! The body of a restore test: check the repository, restore and verify one
//! copy, and look for items whose newest copy is missing or too old.

use std::time::SystemTime;

use lar_domain::backups::{BackupPlan, RestoreTest, TestOutcome, pick_test_snapshot, stale_items};

use super::BackupDeps;
use super::activity::failure_code;
use super::copy_items::subjects;
use super::deps::repo_of;
use super::notices;

/// Share of the repository's data read back at each test.
const READ_PERCENT: u8 = 5;

/// Tests `plan`, keeps the result and reports a failure.
pub(super) async fn test_plan(deps: &BackupDeps, plan: &BackupPlan) -> RestoreTest {
    let test = run_checks(deps, plan, deps.clock.now()).await;
    if let Err(e) = deps.plans.record_test(plan.id, &test).await {
        tracing::warn!(error = %e, plan = plan.id.0, "backup: could not save the restore test");
    }
    if !test.passed() {
        notices::test_failed(deps, plan, &test).await;
    }
    test
}

async fn run_checks(deps: &BackupDeps, plan: &BackupPlan, at: SystemTime) -> RestoreTest {
    let repo = repo_of(plan);
    let mut test = RestoreTest {
        at,
        outcome: TestOutcome::Passed,
        restored: None,
        stale: Vec::new(),
    };
    let fail = |code: String| TestOutcome::Failed { code };
    if let Err(e) = deps.engine.check(&repo, READ_PERCENT).await {
        tracing::warn!(error = %e, plan = plan.id.0, "backup: repository check failed");
        test.outcome = fail(failure_code(&e));
        return test;
    }
    let snapshots = match deps.engine.snapshots(&repo).await {
        Ok(snapshots) => snapshots,
        Err(e) => {
            test.outcome = fail(failure_code(&e));
            return test;
        }
    };
    if let Some(pick) = pick_test_snapshot(&snapshots) {
        if let Err(e) = deps.engine.test_restore(&repo, &pick.id).await {
            tracing::warn!(error = %e, plan = plan.id.0, "backup: test restore failed");
            test.outcome = fail(failure_code(&e));
            return test;
        }
        test.restored = Some(pick.subject.clone());
    }
    let expected = subjects(deps, plan).await.unwrap_or_default();
    test.stale = stale_items(&expected, &snapshots, at, plan.settings.schedule.max_age());
    if !test.stale.is_empty() {
        test.outcome = fail("backup_test_stale_items".to_owned());
    }
    test
}
