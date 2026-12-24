//! Use case tests of the backups feature, on the fakes in `fakes.rs`.

use std::time::SystemTime;

use lar_domain::apps::AppId;
use lar_domain::backups::*;
use lar_domain::files::RelativePath;

use super::fakes::{FakeEngine, NOW, World, world};
use super::*;

#[path = "app_trial_tests.rs"]
mod app_trial_tests;

fn rel(p: &str) -> RelativePath {
    RelativePath::parse(p).unwrap()
}

fn new_plan(folder: &str) -> NewPlan {
    NewPlan {
        settings: PlanSettings {
            profile: lar_domain::backups::BackupProfile::Legacy,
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
async fn an_app_stopped_by_an_interrupted_copy_starts_at_the_next_boot() {
    let w = world(FakeEngine::default());
    let a = AppId::parse("a").unwrap();
    // A normal run leaves nothing to start.
    let plan = with_plan(&w).await;
    StartBackup::new(w.deps.clone()).execute(plan.id).await.unwrap();
    w.tasks.run_all().await;
    assert!(w.deps.runs.stopped_apps().await.unwrap().is_empty());
    w.containers.calls.lock().unwrap().clear();

    // LarOS stopped while `a` and an app uninstalled since were being copied.
    w.deps.runs.remember_stopped(&a).await.unwrap();
    let gone = AppId::parse("gone").unwrap();
    w.deps.runs.remember_stopped(&gone).await.unwrap();
    RecoverInterrupted::new(w.deps.clone()).execute().await;
    assert_eq!(*w.containers.calls.lock().unwrap(), ["Start lar-a"]);
    assert!(w.deps.runs.stopped_apps().await.unwrap().is_empty());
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
async fn protected_updates_cannot_replace_live_data_through_the_generic_restore() {
    let subject = Subject::AppUpdate(AppId::parse("a").unwrap());
    let engine = FakeEngine::default();
    *engine.snapshots.lock().unwrap() = vec![snapshot(subject, &["/DATA/AppData/a"])];
    let w = world(engine);
    let plan = with_plan(&w).await;
    let short = SnapshotId::parse("abcdef01").unwrap();
    let restore = RestoreSnapshot::new(w.deps.clone());
    let err = restore
        .execute(plan.id, short.clone(), RestoreTarget::App)
        .await
        .unwrap_err();
    assert_eq!(err.code(), Some("app_protection_separate"));
    let status = restore
        .execute(plan.id, short, RestoreTarget::Folder)
        .await
        .unwrap();
    assert!(status.folder.unwrap().starts_with("Restored/"));
    w.tasks.run_all().await;
    assert!(w.containers.calls.lock().unwrap().is_empty());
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

#[tokio::test]
async fn profiles_choose_sources_without_stopping_apps_for_settings_only() {
    for (profile, expected) in [
        (BackupProfile::System, vec!["lar-system"]),
        (
            BackupProfile::AppSettings,
            vec!["lar-system", "lar-app-settings=a", "lar-app-settings=b"],
        ),
        (
            BackupProfile::Full,
            vec!["lar-system", "lar-app=a", "lar-app=b", "lar-files"],
        ),
    ] {
        let w = world(FakeEngine::default());
        let mut plan = new_plan("Backups");
        plan.settings.profile = profile;
        let plan = CreatePlan::new(w.deps.clone()).execute(plan).await.unwrap().0;
        StartBackup::new(w.deps.clone()).execute(plan.id).await.unwrap();
        w.tasks.run_all().await;
        let runs = w.runs.0.lock().unwrap();
        assert_eq!(
            runs[0]
                .items
                .iter()
                .map(|item| item.subject.tag())
                .collect::<Vec<_>>(),
            expected
        );
        if profile != BackupProfile::Full {
            assert!(w.containers.calls.lock().unwrap().is_empty());
        }
    }
}

struct FailingApps;

#[async_trait::async_trait]
impl lar_domain::apps::AppRepository for FailingApps {
    async fn list(&self) -> Result<Vec<lar_domain::apps::InstalledApp>, lar_domain::DomainError> {
        Err(lar_domain::DomainError::Unavailable("apps"))
    }
    async fn get(
        &self,
        _: &AppId,
    ) -> Result<Option<lar_domain::apps::InstalledApp>, lar_domain::DomainError> {
        unreachable!()
    }
    async fn save(&self, _: &lar_domain::apps::InstalledApp) -> Result<(), lar_domain::DomainError> {
        unreachable!()
    }
    async fn delete(&self, _: &AppId) -> Result<bool, lar_domain::DomainError> {
        unreachable!()
    }
}

#[tokio::test]
async fn app_list_failure_fails_the_run_and_still_copies_requested_folders() {
    let mut w = world(FakeEngine::default());
    w.deps.apps = std::sync::Arc::new(FailingApps);
    let mut requested = new_plan("Backups");
    requested.settings.system = false;
    let plan = CreatePlan::new(w.deps.clone())
        .execute(requested)
        .await
        .unwrap()
        .0;
    StartBackup::new(w.deps.clone()).execute(plan.id).await.unwrap();
    w.tasks.run_all().await;
    let runs = w.runs.0.lock().unwrap();
    assert_eq!(runs[0].state, RunState::Failed);
    assert_eq!(runs[0].items[0].subject, Subject::AppList);
    assert_eq!(runs[0].items[1].subject, Subject::Folder(rel("Documents")));
    assert!(!w.engine.calls().iter().any(|call| call.contains("lar-system")));
}

#[tokio::test]
async fn app_settings_restore_cannot_replace_app_data() {
    let app = Subject::AppSettings(AppId::parse("a").unwrap());
    let engine = FakeEngine::default();
    *engine.snapshots.lock().unwrap() = vec![snapshot(
        app,
        &[
            "/data/apps/a/docker-compose.yml",
            "/DATA/AppData/a",
            "/var/lib/docker/volumes/a/_data",
        ],
    )];
    let w = world(engine);
    let plan = with_plan(&w).await;
    RestoreSnapshot::new(w.deps.clone())
        .execute(
            plan.id,
            SnapshotId::parse("abcdef01").unwrap(),
            RestoreTarget::App,
        )
        .await
        .unwrap();
    w.tasks.run_all().await;
    assert_eq!(
        w.engine.calls().last().unwrap(),
        "in place abcdef0123456789 [\"/data/apps/a/docker-compose.yml\"] 20251210T205320Z"
    );
}

#[path = "replica_tests.rs"]
mod replica;
