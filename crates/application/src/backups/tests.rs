//! Use case tests of the backups feature, on the fakes in `fakes.rs`.

use std::time::SystemTime;

use lar_domain::apps::AppId;
use lar_domain::backups::*;
use lar_domain::files::RelativePath;

use super::fakes::{FakeEngine, NOW, World, world};
use super::*;

fn rel(p: &str) -> RelativePath {
    RelativePath::parse(p).unwrap()
}

fn new_plan(folder: &str) -> NewPlan {
    NewPlan {
        settings: PlanSettings {
            name: "Daily".into(),
            system: true,
            apps: AppSelection::All,
            folders: vec![rel("Documents")],
            retention: Retention::default(),
            stop_apps: true,
            schedule: BackupSchedule::default(),
            restore_test: true,
        },
        folder: rel(folder),
        password: BackupPassword::parse("a long secret phrase").unwrap(),
    }
}

async fn with_plan(w: &World) -> BackupPlan {
    CreatePlan::new(w.deps.clone())
        .execute(new_plan("Backups"))
        .await
        .unwrap()
        .0
}

#[tokio::test]
async fn creating_opens_the_repository_once_per_folder() {
    let w = world(FakeEngine::default());
    let (plan, opening) = CreatePlan::new(w.deps.clone())
        .execute(new_plan("Backups"))
        .await
        .unwrap();
    assert_eq!(opening, RepoOpening::Created);
    assert_eq!(plan.folder, rel("Backups"));
    let again = CreatePlan::new(w.deps.clone())
        .execute(new_plan("Backups"))
        .await
        .unwrap_err();
    assert_eq!(again.code(), Some("backup_folder_in_use"));
    assert_eq!(w.engine.calls(), ["open Backups"]);
}

#[tokio::test]
async fn a_run_copies_settings_apps_and_folders_stopping_running_apps() {
    let w = world(FakeEngine::default());
    let plan = with_plan(&w).await;
    let run = StartBackup::new(w.deps.clone()).execute(plan.id).await.unwrap();
    assert_eq!(run.state, RunState::Running);
    assert!(w.deps.activity.is_busy());
    w.tasks.run_all().await;
    assert!(!w.deps.activity.is_busy());

    assert_eq!(
        w.engine.calls()[1..],
        [
            "copy lar-system [\"/data\"]",
            "copy lar-app=a [\"/DATA/AppData/a\"]",
            "copy lar-app=b [\"/DATA/AppData/b\"]",
            "copy lar-folder=Documents [\"/DATA/Documents\"]",
            "thin 7",
        ]
    );
    // Only the running app was stopped, and it was started again.
    assert_eq!(*w.containers.calls.lock().unwrap(), ["Stop lar-a", "Start lar-a"]);
    let run = &w.runs.0.lock().unwrap()[0];
    assert_eq!(run.state, RunState::Done);
    assert_eq!(run.items.len(), 4);
    assert_eq!(run.added_bytes(), 40);
}

#[tokio::test]
async fn a_failed_item_fails_the_run_but_not_the_others() {
    let w = world(FakeEngine {
        fail_tag: Some("lar-app=a".into()),
        ..Default::default()
    });
    let plan = with_plan(&w).await;
    StartBackup::new(w.deps.clone()).execute(plan.id).await.unwrap();
    w.tasks.run_all().await;
    let run = &w.runs.0.lock().unwrap()[0];
    assert_eq!(run.state, RunState::Failed);
    assert_eq!(
        run.items[1].outcome,
        ItemOutcome::Failed {
            code: "internal".into()
        }
    );
    assert!(matches!(run.items[2].outcome, ItemOutcome::Done { .. }));
    // The app stopped for the failed copy still runs again.
    assert_eq!(*w.containers.calls.lock().unwrap(), ["Stop lar-a", "Start lar-a"]);
}

#[tokio::test]
async fn one_run_at_a_time() {
    let w = world(FakeEngine::default());
    let plan = with_plan(&w).await;
    let start = StartBackup::new(w.deps.clone());
    start.execute(plan.id).await.unwrap();
    assert_eq!(
        start.execute(plan.id).await.unwrap_err().code(),
        Some("backup_already_running")
    );
    w.tasks.run_all().await;
    assert!(start.execute(plan.id).await.is_ok());
}

fn snapshot(subject: Subject, paths: &[&str]) -> Snapshot {
    Snapshot {
        id: SnapshotId::parse("abcdef0123456789").unwrap(),
        subject,
        time: SystemTime::UNIX_EPOCH + NOW,
        paths: paths.iter().map(|p| (*p).to_owned()).collect(),
        size_bytes: None,
    }
}

#[tokio::test]
async fn an_app_goes_back_in_place_only_on_its_current_paths() {
    let app = Subject::App(AppId::parse("a").unwrap());
    let engine = FakeEngine::default();
    *engine.snapshots.lock().unwrap() = vec![snapshot(app, &["/DATA/AppData/a", "/etc"])];
    let w = world(engine);
    let plan = with_plan(&w).await;
    let short = SnapshotId::parse("abcdef01").unwrap();
    let status = RestoreSnapshot::new(w.deps.clone())
        .execute(plan.id, short, RestoreTarget::App)
        .await
        .unwrap();
    assert_eq!(status.folder, None);
    w.tasks.run_all().await;
    assert_eq!(
        w.engine.calls().last().unwrap(),
        "in place abcdef0123456789 [\"/DATA/AppData/a\"] 20251210T205320Z"
    );
    assert_eq!(*w.containers.calls.lock().unwrap(), ["Stop lar-a", "Start lar-a"]);
    assert_eq!(w.deps.activity.restore().unwrap().state, RestoreState::Done);
}

#[tokio::test]
async fn settings_restore_only_to_a_folder() {
    let engine = FakeEngine::default();
    *engine.snapshots.lock().unwrap() = vec![snapshot(Subject::System, &["/data"])];
    let w = world(engine);
    let plan = with_plan(&w).await;
    let id = SnapshotId::parse("abcdef0123456789").unwrap();
    let restore = RestoreSnapshot::new(w.deps.clone());
    let err = restore
        .execute(plan.id, id.clone(), RestoreTarget::App)
        .await
        .unwrap_err();
    assert_eq!(err.code(), Some("backup_restore_not_app"));
    let status = restore.execute(plan.id, id, RestoreTarget::Folder).await.unwrap();
    assert_eq!(
        status.folder.as_deref(),
        Some("Restored/LarOS 2025-12-10 20.53-abcdef0123456789")
    );
    w.tasks.run_all().await;
    assert_eq!(
        w.engine.calls().last().unwrap(),
        "restore abcdef0123456789 to Restored/LarOS 2025-12-10 20.53-abcdef0123456789"
    );
}

#[tokio::test]
async fn an_uninstalled_app_does_not_go_back_in_place() {
    let gone = Subject::App(AppId::parse("gone").unwrap());
    let engine = FakeEngine::default();
    *engine.snapshots.lock().unwrap() = vec![snapshot(gone, &["/DATA/AppData/gone"])];
    let w = world(engine);
    let plan = with_plan(&w).await;
    let id = SnapshotId::parse("abcdef0123456789").unwrap();
    let err = RestoreSnapshot::new(w.deps.clone())
        .execute(plan.id, id, RestoreTarget::App)
        .await
        .unwrap_err();
    assert_eq!(err.code(), Some("backup_app_not_installed"));
    assert!(!w.deps.activity.is_busy());
}

#[tokio::test]
async fn updating_keeps_the_rules_and_the_overview_shows_the_last_run() {
    let w = world(FakeEngine::default());
    let plan = with_plan(&w).await;
    let mut settings = plan.settings.clone();
    settings.folders = vec![rel("Backups/inner")];
    let err = UpdatePlan::new(w.deps.clone())
        .execute(plan.id, settings)
        .await
        .unwrap_err();
    assert_eq!(err.code(), Some("backup_folder_overlaps_destination"));

    StartBackup::new(w.deps.clone()).execute(plan.id).await.unwrap();
    w.tasks.run_all().await;
    let overview = GetBackups::new(w.deps.clone()).execute().await.unwrap();
    assert!(overview.available);
    assert_eq!(overview.plans[0].last_run.as_ref().unwrap().state, RunState::Done);
    DeletePlan::new(w.deps.clone()).execute(plan.id).await.unwrap();
    assert!(
        GetBackups::new(w.deps.clone())
            .execute()
            .await
            .unwrap()
            .plans
            .is_empty()
    );
}
