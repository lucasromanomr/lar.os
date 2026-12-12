#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

//! Routes under `/api/v1/updates` over fake ports: status, check, install.

mod support {
    pub mod no_session;
}

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::updates::{self, UpdatesState};
use lar_application::updates::{
    CheckForUpdates, GetInstallProgress, GetUpdateStatus, InstallUpdate, UpdateTracker, UpdatesDeps,
};
use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::power::LocalOffset;
use lar_domain::settings::{Settings, SettingsPatch, SettingsStore};
use lar_domain::updates::{
    InstallJournal, InstallLogLine, InstallOutcome, InstallProgress, InstallStep, PackageFetcher, PackageRef,
    PackageUnpacker, Progress, Release, ReleaseAsset, ReleaseFeed, UpdateError, UpdateInstaller, Version,
};
use serde_json::{Value, json};
use time::UtcOffset;
use tower::ServiceExt;

// ---- fake ports -------------------------------------------------------------

/// GitHub with v0.2.0 (stable, with this machine's package) and v0.3.0-beta.1.
#[derive(Default)]
struct Feed {
    down: Mutex<bool>,
    web_only: bool,
}

fn release(tag: &str, prerelease: bool) -> Release {
    let version = Version::parse(tag).unwrap();
    let assets = ["", ".sha256"]
        .map(|ext| format!("lar-{version}-aarch64.tar.gz{ext}"))
        .map(|name| ReleaseAsset {
            url: format!("https://dl.test/{name}"),
            name,
        })
        .to_vec();
    Release {
        version,
        prerelease,
        published_at: Some("2026-12-01T10:00:00Z".into()),
        notes_url: format!("https://github.test/{tag}"),
        notes: "## Fixes\n- faster".into(),
        assets,
    }
}

#[async_trait]
impl ReleaseFeed for Feed {
    async fn releases(&self) -> Result<Vec<Release>, DomainError> {
        if *self.down.lock().unwrap() {
            return Err(DomainError::external("github", "connection refused"));
        }
        if self.web_only {
            let mut r = release("0.1.0", false);
            for suffix in ["", ".sha256"] {
                let name = format!("lar-0.1.0-web.3.tar.gz{suffix}");
                r.assets.push(ReleaseAsset {
                    url: format!("https://dl.test/{name}"),
                    name,
                });
            }
            return Ok(vec![r]);
        }
        Ok(vec![release("0.2.0", false), release("0.3.0-beta.1", true)])
    }
}

/// Fetches, unpacks and installs in memory; `installable` false acts like a development run.
struct Machine {
    installable: bool,
    started: Mutex<Vec<PathBuf>>,
}

#[async_trait]
impl PackageFetcher for Machine {
    async fn fetch(&self, package: &PackageRef, progress: &mut dyn Progress) -> Result<PathBuf, DomainError> {
        progress.verifying().await?;
        Ok(PathBuf::from("/updates").join(&package.file_name))
    }
}

#[async_trait]
impl PackageUnpacker for Machine {
    async fn unpack(&self, _archive: &Path, top_dir: &str) -> Result<PathBuf, DomainError> {
        Ok(PathBuf::from("/updates").join(top_dir))
    }
}

#[async_trait]
impl UpdateInstaller for Machine {
    async fn ensure_installable(&self) -> Result<(), DomainError> {
        if self.installable {
            Ok(())
        } else {
            Err(UpdateError::not_installable("development run"))
        }
    }
    async fn start(&self, dir: &Path, _progress: &InstallProgress) -> Result<(), DomainError> {
        self.started.lock().unwrap().push(dir.to_owned());
        Ok(())
    }
}

#[derive(Default)]
struct Journal(Mutex<Option<InstallProgress>>);

#[async_trait]
impl InstallJournal for Journal {
    async fn read(&self) -> Result<Option<InstallProgress>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn record(&self, state: &InstallProgress, _message: &str) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = Some(state.clone());
        Ok(())
    }
    async fn lines(&self, _started_at: SystemTime) -> Result<Vec<InstallLogLine>, DomainError> {
        Ok(Vec::new())
    }
}

#[derive(Default)]
struct Store(Mutex<Settings>);

#[async_trait]
impl SettingsStore for Store {
    async fn load(&self) -> Result<Settings, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn save(&self, patch: &SettingsPatch) -> Result<Settings, DomainError> {
        patch.clone().apply_to(&mut self.0.lock().unwrap());
        self.load().await
    }
}

struct Fixed;

impl Clock for Fixed {
    fn now(&self) -> SystemTime {
        // 2026-12-10T12:00:00Z
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_796_904_000)
    }
}

#[async_trait]
impl LocalOffset for Fixed {
    async fn offset(&self) -> Result<UtcOffset, DomainError> {
        Ok(UtcOffset::UTC)
    }
}

// ---- helpers ----------------------------------------------------------------

struct Setup {
    app: Router,
    feed: Arc<Feed>,
    machine: Arc<Machine>,
    store: Arc<Store>,
    journal: Arc<Journal>,
}

fn setup(enabled: bool, installable: bool) -> Setup {
    with_web(enabled, installable, false)
}

fn with_web(enabled: bool, installable: bool, web_only: bool) -> Setup {
    let feed = Arc::new(Feed {
        web_only,
        ..Feed::default()
    });
    let machine = Arc::new(Machine {
        installable,
        started: Mutex::default(),
    });
    let store = Arc::new(Store::default());
    let journal = Arc::new(Journal::default());
    let deps = UpdatesDeps {
        feed: enabled.then(|| feed.clone() as Arc<dyn ReleaseFeed>),
        web: web_only.then(|| Arc::new(Web::default()) as Arc<dyn lar_domain::updates::WebInstaller>),
        fetcher: machine.clone(),
        unpacker: machine.clone(),
        installer: machine.clone(),
        journal: journal.clone(),
        settings: store.clone(),
        clock: Arc::new(Fixed),
        offset: Arc::new(Fixed),
        tracker: UpdateTracker::default(),
        current: Version::parse("0.1.0").unwrap(),
        arch: "aarch64".into(),
    };
    let state = UpdatesState {
        status: GetUpdateStatus::new(deps.clone()),
        check: CheckForUpdates::new(deps.clone()),
        progress: GetInstallProgress::new(deps.clone()),
        web: lar_application::updates::InstallWeb::new(deps.clone()),
        install: InstallUpdate::new(deps),
    };
    let app = Router::new().nest("/api/v1/updates", updates::routes(state));
    Setup {
        app,
        feed,
        machine,
        store,
        journal,
    }
}

async fn call(app: &Router, method: &str, uri: &str) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap())
}

// ---- tests ------------------------------------------------------------------

#[tokio::test]
async fn the_status_starts_unchecked() {
    let s = setup(true, true);
    let (status, body) = call(&s.app, "GET", "/api/v1/updates").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({
            "enabled": true,
            "currentVersion": "0.1.0",
            "channel": "stable",
            "latest": null,
            "updateAvailable": false,
            "autoInstall": false,
            "lastCheckedAt": null,
            "state": "idle",
            "progress": null,
            "errorCode": null,
        })
    );
}

#[tokio::test]
async fn a_check_finds_the_channel_release() {
    let s = setup(true, true);
    let (status, body) = call(&s.app, "POST", "/api/v1/updates/check").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["latest"]["version"], "0.2.0");
    assert_eq!(body["latest"]["notes"], "## Fixes\n- faster");
    assert_eq!(body["latest"]["publishedAt"], "2026-12-01T10:00:00Z");
    assert_eq!(body["updateAvailable"], true);
    assert_eq!(body["lastCheckedAt"], "2026-12-10T12:00:00Z");

    s.store
        .save(&SettingsPatch {
            update_channel: Some(lar_domain::settings::UpdateChannel::Beta),
            ..SettingsPatch::default()
        })
        .await
        .unwrap();
    let (_, body) = call(&s.app, "GET", "/api/v1/updates").await;
    assert_eq!(body["channel"], "beta");
    assert_eq!(body["latest"]["version"], "0.3.0-beta.1");
}

#[tokio::test]
async fn a_failed_check_answers_its_code() {
    let s = setup(true, true);
    *s.feed.down.lock().unwrap() = true;
    let (status, body) = call(&s.app, "POST", "/api/v1/updates/check").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["code"], "update_check_failed");
    let (_, body) = call(&s.app, "GET", "/api/v1/updates").await;
    assert_eq!(body["state"], "failed");
    assert_eq!(body["errorCode"], "update_check_failed");
}

#[tokio::test]
async fn install_answers_202_and_hands_the_package_over() {
    let s = setup(true, true);
    call(&s.app, "POST", "/api/v1/updates/check").await;
    let (status, body) = call(&s.app, "POST", "/api/v1/updates/install").await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(body["state"], "downloading");
    for _ in 0..100 {
        if !s.machine.started.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(
        *s.machine.started.lock().unwrap(),
        [PathBuf::from("/updates/lar-0.2.0-aarch64")]
    );
    let (_, body) = call(&s.app, "GET", "/api/v1/updates").await;
    assert_eq!(body["state"], "installing");
    let (status, body) = call(&s.app, "POST", "/api/v1/updates/install").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "update_in_progress");
}

#[tokio::test]
async fn progress_keeps_the_failed_step_and_the_completed_rollback() {
    let s = setup(true, true);
    let (_, before) = call(&s.app, "GET", "/api/v1/updates/progress").await;
    assert!(before.is_null());

    let now = Fixed.now();
    let attempt = InstallProgress {
        started_at: now,
        updated_at: now,
        from: Some(Version::parse("0.1.0").unwrap()),
        to: Some(Version::parse("0.2.0").unwrap()),
        step: InstallStep::Rollback,
        download_percent: 100,
        rollback_from: Some(InstallStep::Health),
        outcome: InstallOutcome::RolledBack,
        finished_at: Some(now),
    };
    s.journal
        .record(&attempt, "Previous release is healthy")
        .await
        .unwrap();
    let (status, body) = call(&s.app, "GET", "/api/v1/updates/progress").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["outcome"], "rolled_back");
    assert_eq!(body["from"], "0.1.0");
    assert_eq!(body["to"], "0.2.0");
    assert_eq!(body["finishedAt"], "2026-12-10T12:00:00Z");
    assert_eq!(
        body["steps"],
        json!([
            {"name":"download","status":"done"}, {"name":"verify","status":"done"},
            {"name":"install","status":"done"}, {"name":"restart","status":"done"},
            {"name":"health","status":"failed"}, {"name":"rollback","status":"done"},
        ])
    );
}

#[tokio::test]
async fn install_refuses_with_a_reason() {
    let s = setup(true, true);
    let (status, body) = call(&s.app, "POST", "/api/v1/updates/install").await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::CONFLICT, Some("update_not_available"))
    );

    let dev = setup(true, false);
    call(&dev.app, "POST", "/api/v1/updates/check").await;
    let (status, body) = call(&dev.app, "POST", "/api/v1/updates/install").await;
    assert_eq!(
        (status, body["code"].as_str()),
        (StatusCode::CONFLICT, Some("update_not_installable"))
    );
}

#[tokio::test]
async fn without_a_repository_updates_are_off() {
    let s = setup(false, true);
    let (status, body) = call(&s.app, "GET", "/api/v1/updates").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["enabled"], false);
    for path in [
        "/api/v1/updates/check",
        "/api/v1/updates/install",
        "/api/v1/updates/web/1",
    ] {
        let (status, body) = call(&s.app, "POST", path).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{path}");
        assert_eq!(body["code"], "updates_disabled");
    }
}

#[derive(Default)]
struct Web(Mutex<u32>);

#[async_trait]
impl lar_domain::updates::WebInstaller for Web {
    async fn revision(&self) -> Result<u32, DomainError> {
        Ok(*self.0.lock().unwrap())
    }
    async fn install(&self, revision: u32, package: &PackageRef) -> Result<(), DomainError> {
        assert_eq!(package.file_name, "lar-0.1.0-web.3.tar.gz");
        *self.0.lock().unwrap() = revision;
        Ok(())
    }
    async fn restore(&self) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = 0;
        Ok(())
    }
}

#[tokio::test]
async fn web_offer_is_manual_and_revision_bound_and_does_not_start_the_full_installer() {
    let s = with_web(true, true, true);
    let (_, status) = call(&s.app, "POST", "/api/v1/updates/check").await;
    assert_eq!(status["web"], json!({"current":0, "available":3}));
    assert_eq!(status["updateAvailable"], false);
    for (path, expected) in [
        ("02", StatusCode::BAD_REQUEST),
        ("4", StatusCode::CONFLICT),
        ("3", StatusCode::OK),
        ("3", StatusCode::CONFLICT),
    ] {
        assert_eq!(
            call(&s.app, "POST", &format!("/api/v1/updates/web/{path}"))
                .await
                .0,
            expected
        );
    }
    assert_eq!(
        call(&s.app, "GET", "/api/v1/updates").await.1["web"],
        json!({"current":3,"available":null})
    );
    assert_eq!(
        call(&s.app, "POST", "/api/v1/updates/web/0").await.0,
        StatusCode::OK
    );
    assert!(s.machine.started.lock().unwrap().is_empty());
    let anonymous = support::no_session::without_session(s.app);
    assert_eq!(
        call(&anonymous, "POST", "/api/v1/updates/web/3").await.0,
        StatusCode::UNAUTHORIZED
    );
}
