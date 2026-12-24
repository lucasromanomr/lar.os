#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

//! Routes of `/api/v1/backups` over ports in memory.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::backups::{self, BackupsState};
use lar_application::backups::*;
use lar_domain::DomainError;
use lar_domain::apps::*;
use lar_domain::auth::Clock;
use lar_domain::backups::*;
use lar_domain::files::RelativePath;
use serde_json::{Value, json};
use tower::ServiceExt;

#[path = "backups/file_versions.rs"]
mod file_versions;

#[path = "backups/app_trial.rs"]
mod app_trial;

const T: Duration = Duration::from_secs(1_765_400_000);

struct Fixed;
impl Clock for Fixed {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + T
    }
}

/// Plans, runs, restic and the machine, all in one.
#[derive(Default)]
struct World {
    plans: Mutex<Vec<BackupPlan>>,
    runs: Mutex<Vec<BackupRun>>,
    tasks: Mutex<Vec<BackgroundTask>>,
}

#[async_trait]
impl PlanStore for World {
    async fn list(&self) -> Result<Vec<BackupPlan>, DomainError> {
        Ok(self.plans.lock().unwrap().clone())
    }
    async fn get(&self, id: PlanId) -> Result<Option<BackupPlan>, DomainError> {
        Ok(self.plans.lock().unwrap().iter().find(|p| p.id == id).cloned())
    }
    async fn insert(&self, plan: &NewPlan, at: SystemTime) -> Result<BackupPlan, DomainError> {
        let mut plans = self.plans.lock().unwrap();
        let saved = BackupPlan {
            id: PlanId(plans.len() as i64 + 1),
            settings: plan.settings.clone(),
            folder: plan.folder.clone(),
            password: plan.password.clone(),
            created_at: at,
            schedule_since: at,
            last_test: None,
        };
        plans.push(saved.clone());
        Ok(saved)
    }
    async fn record_test(&self, _: PlanId, _: &RestoreTest) -> Result<(), DomainError> {
        Ok(())
    }
    async fn update(&self, id: PlanId, s: &PlanSettings, _: SystemTime) -> Result<(), DomainError> {
        let mut plans = self.plans.lock().unwrap();
        plans.iter_mut().find(|p| p.id == id).unwrap().settings = s.clone();
        Ok(())
    }
    async fn delete(&self, id: PlanId) -> Result<bool, DomainError> {
        let mut plans = self.plans.lock().unwrap();
        let n = plans.len();
        plans.retain(|p| p.id != id);
        Ok(plans.len() < n)
    }
}

#[async_trait]
impl RunStore for World {
    async fn start(&self, plan: PlanId, at: SystemTime) -> Result<BackupRun, DomainError> {
        let run = BackupRun {
            id: RunId(1),
            plan,
            started_at: at,
            finished_at: None,
            state: RunState::Running,
            items: vec![],
        };
        self.runs.lock().unwrap().push(run.clone());
        Ok(run)
    }
    async fn save(&self, _: &BackupRun) -> Result<(), DomainError> {
        Ok(())
    }
    async fn list(&self, _: PlanId, _: u32) -> Result<Vec<BackupRun>, DomainError> {
        Ok(self.runs.lock().unwrap().clone())
    }
    async fn interrupt_unfinished(&self, _: SystemTime) -> Result<(), DomainError> {
        Ok(())
    }
    async fn remember_stopped(&self, _: &AppId) -> Result<(), DomainError> {
        Ok(())
    }
    async fn forget_stopped(&self, _: &AppId) -> Result<(), DomainError> {
        Ok(())
    }
    async fn stopped_apps(&self) -> Result<Vec<AppId>, DomainError> {
        Ok(vec![])
    }
}

#[async_trait]
impl BackupEngine for World {
    async fn available(&self) -> bool {
        true
    }
    async fn open_or_init(&self, r: &BackupRepo) -> Result<RepoOpening, DomainError> {
        Ok(if r.folder.as_str() == "Old" {
            RepoOpening::Opened
        } else {
            RepoOpening::Created
        })
    }
    async fn copy(
        &self,
        _: &BackupRepo,
        _: &Subject,
        _: &[PathBuf],
        _: &[PathBuf],
    ) -> Result<CopyStats, DomainError> {
        unimplemented!()
    }
    async fn snapshots(&self, _: &BackupRepo) -> Result<Vec<Snapshot>, DomainError> {
        Ok(vec![
            Snapshot {
                id: SnapshotId::parse("abcdef0123456789").unwrap(),
                subject: Subject::System,
                time: SystemTime::UNIX_EPOCH + T,
                paths: vec!["/var/lib/lar".into()],
                size_bytes: Some(42),
            },
            Snapshot {
                id: SnapshotId::parse("aabbccddeeff0011")?,
                subject: Subject::App(AppId::parse("laros--memos")?),
                time: SystemTime::UNIX_EPOCH + T,
                paths: vec!["/DATA/AppData/laros--memos/data".into()],
                size_bytes: None,
            },
        ])
    }
    async fn test_memos(&self, _: &BackupRepo, _: &MemosCopy<'_>) -> Result<(), TrialFailure> {
        Ok(())
    }
    async fn thin(&self, _: &BackupRepo, _: &Retention) -> Result<(), DomainError> {
        Ok(())
    }
    async fn restore_to(&self, _: &BackupRepo, _: &SnapshotId, _: &RelativePath) -> Result<(), DomainError> {
        Ok(())
    }
    async fn check(&self, _: &BackupRepo, _: u8) -> Result<(), DomainError> {
        Ok(())
    }
    async fn prepare_settings_recovery(&self, _: &BackupRepo, _: &Snapshot) -> Result<PathBuf, DomainError> {
        Ok("/var/lib/lar/cache/recovery/.test/settings.db".into())
    }
    async fn test_restore(&self, _: &BackupRepo, _: &SnapshotId) -> Result<(), DomainError> {
        Ok(())
    }
    async fn restore_in_place(
        &self,
        _: &BackupRepo,
        _: &SnapshotId,
        _: &[PathBuf],
        _: &str,
    ) -> Result<(), DomainError> {
        Ok(())
    }
}

#[async_trait]
impl BackupSources for World {
    async fn paths(&self, _: &Subject) -> Result<SourcePaths, DomainError> {
        Ok(SourcePaths::default())
    }
}

#[async_trait]
impl AppRepository for World {
    async fn list(&self) -> Result<Vec<InstalledApp>, DomainError> {
        Ok(vec![])
    }
    async fn get(&self, _: &AppId) -> Result<Option<InstalledApp>, DomainError> {
        Ok(None)
    }
    async fn save(&self, _: &InstalledApp) -> Result<(), DomainError> {
        Ok(())
    }
    async fn delete(&self, _: &AppId) -> Result<bool, DomainError> {
        Ok(false)
    }
}

#[async_trait]
impl ContainerEngine for World {
    async fn list_containers(&self) -> Result<Vec<AppContainer>, DomainError> {
        Ok(vec![])
    }
    async fn control(&self, _: &ComposeProject, _: ContainerAction) -> Result<(), DomainError> {
        Ok(())
    }
    async fn logs(&self, _: &ComposeProject, _: LogQuery) -> Result<LogLines, DomainError> {
        unimplemented!()
    }
    async fn stats(&self, _: &ComposeProject) -> Result<Vec<ContainerUsage>, DomainError> {
        Ok(vec![])
    }
}

impl TaskRunner for World {
    /// Kept, never run: the run stays busy for the whole test.
    fn spawn(&self, task: BackgroundTask) {
        self.tasks.lock().unwrap().push(task);
    }
}

#[async_trait]
impl lar_domain::notifications::Notifier for World {
    async fn notify(&self, _: lar_domain::notifications::NewNotification) {}
}

#[async_trait]
impl lar_domain::power::LocalOffset for World {
    async fn offset(&self) -> Result<time::UtcOffset, DomainError> {
        Ok(time::UtcOffset::UTC)
    }
}

#[derive(Debug)]
struct Export;

#[async_trait]
impl SnapshotExporter for Export {
    async fn download(&self, _: &BackupRepo, _: &SnapshotId) -> Result<ExportFile, DomainError> {
        let stream = futures_util::stream::once(async { Ok(bytes::Bytes::from_static(b"archive")) });
        Ok(ExportFile {
            size: 7,
            body: lar_domain::files::ByteStream::new(stream),
        })
    }
    async fn upload(&self, _: &BackupRepo, id: &SnapshotId, drive: i64) -> Result<String, DomainError> {
        assert_eq!(drive, 3);
        Ok(format!("LarOS Backups/{id}.tar"))
    }
}

#[path = "backups/replica.rs"]
mod replica;

fn app() -> Router {
    let drive = Arc::new(replica::Drive::default());
    let w = Arc::new(World::default());
    let deps = BackupDeps {
        replica: Some(ReplicaPorts {
            store: drive.clone(),
            target: drive,
        }),
        plans: w.clone(),
        runs: w.clone(),
        engine: w.clone(),
        sources: w.clone(),
        apps: w.clone(),
        containers: w.clone(),
        tasks: w.clone(),
        clock: Arc::new(Fixed),
        activity: Arc::new(Activity::default()),
        notifier: w.clone(),
        offset: w.clone(),
    };
    let state = BackupsState {
        replica: ManageReplica(deps.clone()),
        export: ExportSnapshot::new(deps.clone(), Arc::new(Export)),
        get: GetBackups::new(deps.clone()),
        create: CreatePlan::new(deps.clone()),
        update: UpdatePlan::new(deps.clone()),
        delete: DeletePlan::new(deps.clone()),
        start: StartBackup::new(deps.clone()),
        runs: ListRuns::new(deps.clone()),
        snapshots: ListSnapshots::new(deps.clone()),
        trial: lar_application::backups::TestBackupApp::new(deps.clone()),
        restore: RestoreSnapshot::new(deps.clone()),
        versions: FileVersions::new(deps.clone(), w),
        test: StartRestoreTest::new(deps),
    };
    Router::new().nest("/api/v1/backups", backups::routes(state))
}

async fn call(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(v) => {
            req = req.header(header::CONTENT_TYPE, "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

fn settings() -> Value {
    json!({
        "name": "Daily", "system": true, "allApps": true, "apps": [], "folders": ["Documents"],
        "retention": { "last": 3, "daily": 7, "weekly": 4, "monthly": 6 }, "stopApps": true,
        "schedule": { "enabled": true, "repeat": "weekly", "weekday": "sunday", "time": "03:30" },
        "restoreTest": true
    })
}

#[tokio::test]
async fn creates_a_plan_without_ever_returning_the_password() {
    let app = app();
    let body = json!({ "settings": settings(), "folder": "Old", "password": "a long secret phrase" });
    let (status, created) = call(&app, "POST", "/api/v1/backups/plans", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["opened"], true);
    assert_eq!(created["plan"]["settings"]["folders"], json!(["Documents"]));
    assert!(!created.to_string().contains("secret"));

    let (status, overview) = call(&app, "GET", "/api/v1/backups", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(overview["available"], true);
    assert_eq!(overview["plans"][0]["folder"], "Old");
    // 2025-12-10 is a Wednesday: next Sunday at 03:30 UTC.
    assert_eq!(overview["plans"][0]["nextRun"], "2025-12-14T03:30:00Z");
    assert_eq!(overview["plans"][0]["settings"]["schedule"]["weekday"], "sunday");
    assert_eq!(overview["testingPlanId"], Value::Null);
    assert!(!overview.to_string().contains("secret"));
}

#[tokio::test]
async fn refuses_broken_rules_with_their_codes() {
    let app = app();
    let short = json!({ "settings": settings(), "folder": "B", "password": "short" });
    let (status, body) = call(&app, "POST", "/api/v1/backups/plans", Some(short)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "backup_password_too_short");

    let mut overlapping = settings();
    overlapping["folders"] = json!(["B/inner"]);
    let body = json!({ "settings": overlapping, "folder": "B", "password": "a long secret phrase" });
    let (_, body) = call(&app, "POST", "/api/v1/backups/plans", Some(body)).await;
    assert_eq!(body["code"], "backup_folder_overlaps_destination");
    assert_eq!(body["params"]["folder"], "B/inner");

    let (status, _) = call(&app, "POST", "/api/v1/backups/plans/9/run", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let mut no_day = settings();
    no_day["schedule"] = json!({ "enabled": true, "repeat": "weekly", "time": "03:00" });
    let body = json!({ "settings": no_day, "folder": "C", "password": "a long secret phrase" });
    let (status, _) = call(&app, "POST", "/api/v1/backups/plans", Some(body)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let body = json!({ "settings": settings(), "folder": "D", "password": "a long secret phrase" });
    call(&app, "POST", "/api/v1/backups/plans", Some(body)).await;
    let (status, body) = call(&app, "POST", "/api/v1/backups/plans/1/test", None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "backup_never_run");
}

#[tokio::test]
async fn runs_lists_restores_and_deletes() {
    let app = app();
    let body = json!({ "settings": settings(), "folder": "B", "password": "a long secret phrase" });
    call(&app, "POST", "/api/v1/backups/plans", Some(body)).await;

    let (status, run) = call(&app, "POST", "/api/v1/backups/plans/1/run", None).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(run["state"], "running");
    let (status, busy) = call(&app, "POST", "/api/v1/backups/plans/1/run", None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(busy["code"], "backup_already_running");

    let (_, runs) = call(&app, "GET", "/api/v1/backups/plans/1/runs", None).await;
    assert_eq!(runs.as_array().unwrap().len(), 1);
    let (_, snaps) = call(&app, "GET", "/api/v1/backups/plans/1/snapshots", None).await;
    assert_eq!(snaps[0]["subject"]["kind"], "system");
    assert_eq!(snaps[0]["sizeBytes"], 42);

    let (status, _) = call(
        &app,
        "POST",
        "/api/v1/backups/plans/1/snapshots/..%2Fetc/restore",
        Some(json!({ "to": "folder" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // Still busy with the run, so the restore waits its turn.
    let restore = Some(json!({ "to": "folder" }));
    let (status, _) = call(
        &app,
        "POST",
        "/api/v1/backups/plans/1/snapshots/abcdef01/restore",
        restore,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, _) = call(&app, "PUT", "/api/v1/backups/plans/1", Some(settings())).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn restores_into_a_folder_and_forgets_plans() {
    let app = app();
    let body = json!({ "settings": settings(), "folder": "B", "password": "a long secret phrase" });
    call(&app, "POST", "/api/v1/backups/plans", Some(body)).await;
    let restore = Some(json!({ "to": "folder" }));
    let (status, started) = call(
        &app,
        "POST",
        "/api/v1/backups/plans/1/snapshots/abcdef01/restore",
        restore,
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(started["state"], "running");
    assert_eq!(
        started["folder"],
        "Restored/LarOS 2025-12-10 20.53-abcdef0123456789"
    );
    let in_place = Some(json!({ "to": "app" }));
    let (status, _) = call(
        &app,
        "POST",
        "/api/v1/backups/plans/1/snapshots/abcdef01/restore",
        in_place,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (_, overview) = call(&app, "GET", "/api/v1/backups", None).await;
    assert_eq!(overview["busy"], true);
    assert_eq!(overview["restore"]["subject"]["kind"], "system");
}

#[tokio::test]
async fn opens_existing_copies_and_stages_system_settings_without_a_plan() {
    let app = app();
    let credentials = json!({ "folder": "Old", "password": "a long secret phrase" });
    let (status, copies) = call(
        &app,
        "POST",
        "/api/v1/backups/recovery/snapshots",
        Some(credentials.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(copies[0]["subject"]["kind"], "system");
    assert!(!copies.to_string().contains("secret"));

    let (status, running) = call(
        &app,
        "POST",
        "/api/v1/backups/recovery/snapshots/abcdef01/restore",
        Some(credentials),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(running["state"], "running");
    assert_eq!(running["planId"], Value::Null);
    assert_eq!(running["folder"], Value::Null);
    assert_eq!(running["settingsFile"], Value::Null);
    let (_, overview) = call(&app, "GET", "/api/v1/backups", None).await;
    assert_eq!(overview["plans"], json!([]));

    let (_, error) = call(
        &app,
        "POST",
        "/api/v1/backups/recovery/snapshots",
        Some(json!({ "folder": "", "password": "a long secret phrase" })),
    )
    .await;
    assert_eq!(error["code"], "backup_folder_is_root");
}

#[tokio::test]
async fn deletes_a_plan() {
    let app = app();
    let body = json!({ "settings": settings(), "folder": "B", "password": "a long secret phrase" });
    call(&app, "POST", "/api/v1/backups/plans", Some(body)).await;
    let (status, _) = call(&app, "DELETE", "/api/v1/backups/plans/1", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = call(&app, "DELETE", "/api/v1/backups/plans/1", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn exports_only_existing_copies_and_releases_the_plan() {
    let app = app();
    let body = json!({ "settings": settings(), "folder": "Old", "password": "a long secret phrase" });
    let (status, _) = call(&app, "POST", "/api/v1/backups/plans", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED);
    let snapshots = "/api/v1/backups/plans/1/snapshots";
    let (status, _) = call(&app, "GET", &format!("{snapshots}/deadbeef/download"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let copy = format!("{snapshots}/abcdef0123456789");
    let request = Request::get(format!("{copy}/download"))
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(request).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-store");
    assert_eq!(res.headers()[header::CONTENT_LENGTH], "7");
    assert_eq!(
        res.headers()[header::CONTENT_DISPOSITION],
        "attachment; filename=\"lar-backup-abcdef0123456789.tar\""
    );
    assert_eq!(res.into_body().collect().await.unwrap().to_bytes(), "archive");

    let (status, name) = call(&app, "POST", &format!("{copy}/drive/3"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(name, "LarOS Backups/abcdef0123456789.tar");
    let (status, _) = call(&app, "POST", "/api/v1/backups/plans/1/run", None).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let (status, _) = call(&app, "POST", &format!("{copy}/drive/3"), None).await;
    assert_eq!(status, StatusCode::CONFLICT);
}
