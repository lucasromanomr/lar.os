//! Fake ports and test router for the updates routes.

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
    InstallJournal, InstallLogLine, InstallProgress, PackageFetcher, PackageRef, PackageUnpacker, Progress,
    Release, ReleaseAsset, ReleaseFeed, UpdateError, UpdateInstaller, Version,
};
use serde_json::Value;
use time::UtcOffset;
use tower::ServiceExt;

#[derive(Default)]
pub(super) struct Feed {
    pub(super) error: Mutex<Option<DomainError>>,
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
        if let Some(error) = self.error.lock().unwrap().take() {
            return Err(error);
        }
        Ok(vec![release("0.2.0", false), release("0.3.0-beta.1", true)])
    }
}

/// Fetches, unpacks and installs in memory; `installable` false acts like a development run.
pub(super) struct Machine {
    installable: bool,
    pub(super) started: Mutex<Vec<PathBuf>>,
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
pub(super) struct Journal(Mutex<Option<InstallProgress>>);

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
pub(super) struct Store(Mutex<Settings>);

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

pub(super) struct Fixed;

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

pub(super) struct Setup {
    pub(super) app: Router,
    pub(super) feed: Arc<Feed>,
    pub(super) machine: Arc<Machine>,
    pub(super) store: Arc<Store>,
    pub(super) journal: Arc<Journal>,
}

pub(super) fn setup(enabled: bool, installable: bool) -> Setup {
    let feed = Arc::new(Feed::default());
    let machine = Arc::new(Machine {
        installable,
        started: Mutex::default(),
    });
    let store = Arc::new(Store::default());
    let journal = Arc::new(Journal::default());
    let deps = UpdatesDeps {
        feed: enabled.then(|| feed.clone() as Arc<dyn ReleaseFeed>),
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

pub(super) async fn call(app: &Router, method: &str, uri: &str) -> (StatusCode, Value) {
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
