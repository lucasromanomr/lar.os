//! Startup rehearsals must never affect live app state or integrity-test results.

use super::*;

#[tokio::test]
async fn trial_reports_skips_separately_from_unusable_data_without_restoring_in_place() {
    for (trial_failure, expected) in [
        (None, "backup_trial_passed"),
        (Some(TrialFailure::Startup), "backup_trial_failed"),
        (Some(TrialFailure::Capacity), "backup_trial_capacity"),
        (Some(TrialFailure::Image), "backup_trial_image"),
        (Some(TrialFailure::Isolation), "backup_trial_isolation"),
    ] {
        let w = world(FakeEngine {
            trial_failure,
            ..Default::default()
        });
        let plan = with_plan(&w).await;
        let id = SnapshotId::parse("1122334455667788").unwrap();
        w.engine.snapshots.lock().unwrap().push(Snapshot {
            id: id.clone(),
            subject: Subject::App(AppId::parse("laros--memos").unwrap()),
            time: SystemTime::UNIX_EPOCH,
            paths: vec!["/DATA/AppData/laros--memos/data".into()],
            size_bytes: None,
        });
        let check = TestBackupApp::new(w.deps.clone());
        let lock = Activity::claim(&w.deps.activity).unwrap();
        let busy = check.execute(plan.id, id.clone()).await.unwrap_err();
        assert_eq!(busy.code(), Some("backup_already_running"));
        drop(lock);
        let result = check.execute(plan.id, id).await;
        assert_eq!(result.is_err(), trial_failure.is_some());
        assert!(!w.deps.activity.is_busy());
        assert_eq!(w.deps.activity.restore(), None);
        assert_eq!(w.deps.plan(plan.id).await.unwrap().last_test, None);
        assert_eq!(w.engine.calls(), ["open Backups", "test_memos 1122334455667788"]);
        let notices = w.notices.0.lock().unwrap();
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].code, expected);
        assert_eq!(notices[0].param("copy"), Some("11223344"));
    }
}
