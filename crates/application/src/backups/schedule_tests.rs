//! Tests of scheduled runs, restore tests and their notifications.

use std::time::{Duration, SystemTime};

use lar_domain::apps::AppId;
use lar_domain::backups::*;
use lar_domain::files::RelativePath;
use lar_domain::power::TimeOfDay;

use super::fakes::{FakeEngine, NOW, World, world};
use super::*;

const DAY: Duration = Duration::from_secs(86_400);

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + NOW
}

/// A plan made 40 days ago, with a daily 03:00 schedule when `scheduled`.
async fn old_plan(w: &World, scheduled: bool) -> BackupPlan {
    let mut settings = PlanSettings {
        profile: lar_domain::backups::BackupProfile::Legacy,
        name: "Nightly".into(),
        system: true,
        apps: AppSelection::All,
        folders: vec![RelativePath::parse("Documents").unwrap()],
        retention: Retention::default(),
        stop_apps: false,
        schedule: BackupSchedule::default(),
        restore_test: true,
    };
    settings.schedule = BackupSchedule {
        enabled: scheduled,
        repeat: BackupRepeat::Daily,
        time: TimeOfDay::new(3, 0).unwrap(),
    };
    let new = NewPlan {
        settings,
        folder: RelativePath::parse("Backups").unwrap(),
        password: BackupPassword::parse("a long secret phrase").unwrap(),
    };
    let (mut plan, _) = CreatePlan::new(w.deps.clone()).execute(new).await.unwrap();
    plan.created_at = now() - 40 * DAY;
    plan.schedule_since = plan.created_at;
    w.plans.0.lock().unwrap()[0] = plan.clone();
    plan
}

fn snap(id: &str, subject: Subject, age: Duration) -> Snapshot {
    Snapshot {
        id: SnapshotId::parse(id).unwrap(),
        subject,
        time: now() - age,
        paths: vec![],
        size_bytes: None,
    }
}

fn app(id: &str) -> Subject {
    Subject::App(AppId::parse(id).unwrap())
}

/// Fresh copies of every item of the plan; app `b`'s is `b_age` old.
fn copies(b_age: Duration) -> Vec<Snapshot> {
    vec![
        snap("aaaaaaa1", Subject::System, DAY / 2),
        snap("aaaaaaa2", app("a"), DAY / 2),
        snap("aaaaaaa3", app("b"), b_age),
        snap(
            "aaaaaaa4",
            Subject::Folder(RelativePath::parse("Documents").unwrap()),
            DAY / 2,
        ),
    ]
}

#[tokio::test]
async fn a_failed_run_is_reported() {
    let w = world(FakeEngine {
        fail_tag: Some("lar-app=b".into()),
        ..Default::default()
    });
    let plan = old_plan(&w, false).await;
    StartBackup::new(w.deps.clone()).execute(plan.id).await.unwrap();
    w.tasks.run_all().await;
    let notices = w.notices.0.lock().unwrap();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].code, "backup_failed");
    assert_eq!(notices[0].param("plan"), Some("Nightly"));
    assert_eq!(notices[0].param("failed"), Some("1"));
}

#[tokio::test]
async fn a_due_schedule_starts_one_run_per_moment() {
    let w = world(FakeEngine::default());
    let plan = old_plan(&w, true).await;
    let scheduled = RunScheduled::new(w.deps.clone());
    assert_eq!(scheduled.execute().await.unwrap(), Some(Started::Backup(plan.id)));
    // Busy while it runs; done, today's moment is paid.
    assert_eq!(scheduled.execute().await.unwrap(), None);
    w.tasks.run_all().await;
    *w.engine.snapshots.lock().unwrap() = copies(DAY / 2);
    // Next comes the monthly test, owed since the plan is 40 days old.
    assert_eq!(
        scheduled.execute().await.unwrap(),
        Some(Started::RestoreTest(plan.id))
    );
    w.tasks.run_all().await;
    assert_eq!(scheduled.execute().await.unwrap(), None);
    let tested = w.plans.0.lock().unwrap()[0].last_test.clone().unwrap();
    assert!(tested.passed(), "{tested:?}");
    assert_eq!(tested.restored, Some(Subject::System));
    assert!(w.engine.calls().contains(&"test restore aaaaaaa1".to_owned()));
    assert!(w.notices.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_new_timetable_owes_nothing_from_before() {
    let w = world(FakeEngine::default());
    let plan = old_plan(&w, false).await;
    let mut settings = plan.settings.clone();
    settings.schedule.enabled = true;
    settings.restore_test = false;
    UpdatePlan::new(w.deps.clone())
        .execute(plan.id, settings)
        .await
        .unwrap();
    assert_eq!(RunScheduled::new(w.deps.clone()).execute().await.unwrap(), None);
}

#[tokio::test]
async fn an_old_copy_fails_the_test() {
    let w = world(FakeEngine::default());
    let plan = old_plan(&w, true).await;
    StartBackup::new(w.deps.clone()).execute(plan.id).await.unwrap();
    w.tasks.run_all().await;
    *w.engine.snapshots.lock().unwrap() = copies(5 * DAY);
    StartRestoreTest::new(w.deps.clone())
        .execute(plan.id)
        .await
        .unwrap();
    assert_eq!(w.deps.activity.testing(), Some(plan.id));
    w.tasks.run_all().await;
    assert_eq!(w.deps.activity.testing(), None);
    let tested = w.plans.0.lock().unwrap()[0].last_test.clone().unwrap();
    assert_eq!(
        tested.outcome,
        TestOutcome::Failed {
            code: "backup_test_stale_items".into()
        }
    );
    assert_eq!(tested.stale, vec![app("b")]);
    let notices = w.notices.0.lock().unwrap();
    assert_eq!(notices[0].code, "backup_test_failed");
    assert_eq!(notices[0].param("reason"), Some("backup_test_stale_items"));
}

#[tokio::test]
async fn a_damaged_repository_stops_the_test() {
    let w = world(FakeEngine {
        check_fails: Some("backup_repository_damaged"),
        ..Default::default()
    });
    let plan = old_plan(&w, false).await;
    let test = StartRestoreTest::new(w.deps.clone());
    assert_eq!(
        test.execute(plan.id).await.unwrap_err().code(),
        Some("backup_never_run")
    );
    StartBackup::new(w.deps.clone()).execute(plan.id).await.unwrap();
    w.tasks.run_all().await;
    test.execute(plan.id).await.unwrap();
    w.tasks.run_all().await;
    let tested = w.plans.0.lock().unwrap()[0].last_test.clone().unwrap();
    assert_eq!(
        tested.outcome,
        TestOutcome::Failed {
            code: "backup_repository_damaged".into()
        }
    );
    assert!(!w.engine.calls().iter().any(|c| c.starts_with("test restore")));
}
