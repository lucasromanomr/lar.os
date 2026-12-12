//! In-memory ports shared by the updates use-case tests.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::power::LocalOffset;
use lar_domain::settings::{Settings, SettingsPatch, SettingsStore};
use lar_domain::updates::{
    InstallJournal, InstallLogLine, InstallProgress, LatestReleases, PackageFetcher, PackageRef,
    PackageUnpacker, Progress, Release, ReleaseAsset, ReleaseFeed, UpdateError, UpdateInstaller, Version,
};
use time::UtcOffset;

use super::{UpdateTracker, UpdatesDeps};

const ARCH: &str = "aarch64";

fn release(tag: &str, prerelease: bool) -> Option<Release> {
    let version = Version::parse(tag).ok()?;
    let assets = ["", ".sha256"]
        .iter()
        .map(|ext| {
            let name = format!("lar-{version}-{ARCH}.tar.gz{ext}");
            ReleaseAsset {
                url: format!("https://dl.test/{name}"),
                name,
            }
        })
        .collect();
    Some(Release {
        version,
        prerelease,
        published_at: Some("2026-12-01T10:00:00Z".into()),
        notes_url: format!("https://dl.test/{tag}"),
        notes: "Fixes".into(),
        assets,
    })
}

#[derive(Default)]
pub struct Feed(Mutex<Option<Vec<Release>>>);

impl Feed {
    /// Lists these tags; ones that are not versions are dropped, as the real feed does.
    pub fn set(&self, tags: &[(&str, bool)]) {
        *self.0.lock().unwrap() = Some(tags.iter().filter_map(|(t, p)| release(t, *p)).collect());
    }
    pub fn fail(&self) {
        *self.0.lock().unwrap() = None;
    }
}

#[async_trait]
impl ReleaseFeed for Feed {
    async fn releases(&self) -> Result<Vec<Release>, DomainError> {
        self.0
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| DomainError::external("github", "connection refused"))
    }
}

#[derive(Default)]
pub struct Packages {
    fetched: Mutex<Vec<String>>,
    corrupt: Mutex<bool>,
}

impl Packages {
    pub fn fetched(&self) -> Vec<String> {
        self.fetched.lock().unwrap().clone()
    }
    pub fn corrupt(&self) {
        *self.corrupt.lock().unwrap() = true;
    }
}

#[async_trait]
impl PackageFetcher for Packages {
    async fn fetch(&self, package: &PackageRef, progress: &mut dyn Progress) -> Result<PathBuf, DomainError> {
        progress.downloaded(50).await?;
        progress.verifying().await?;
        self.fetched.lock().unwrap().push(package.file_name.clone());
        if *self.corrupt.lock().unwrap() {
            return Err(UpdateError::checksum_mismatch());
        }
        Ok(PathBuf::from("/updates").join(&package.file_name))
    }
}

#[async_trait]
impl PackageUnpacker for Packages {
    async fn unpack(&self, _archive: &Path, top_dir: &str) -> Result<PathBuf, DomainError> {
        Ok(PathBuf::from("/updates").join(top_dir))
    }
}

#[derive(Default)]
pub struct Installer {
    started: Mutex<Vec<String>>,
    refuse: Mutex<bool>,
}

impl Installer {
    pub fn started(&self) -> Vec<String> {
        self.started.lock().unwrap().clone()
    }
    pub fn refuse(&self) {
        *self.refuse.lock().unwrap() = true;
    }
}

#[async_trait]
impl UpdateInstaller for Installer {
    async fn ensure_installable(&self) -> Result<(), DomainError> {
        if *self.refuse.lock().unwrap() {
            return Err(UpdateError::not_installable("not running from /opt/lar"));
        }
        Ok(())
    }
    async fn start(&self, dir: &Path, _progress: &InstallProgress) -> Result<(), DomainError> {
        self.started.lock().unwrap().push(dir.display().to_string());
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
pub struct MemorySettings(Mutex<Settings>);

impl MemorySettings {
    pub fn save_now(&self, patch: SettingsPatch) {
        patch.apply_to(&mut self.0.lock().unwrap());
    }
}

#[async_trait]
impl SettingsStore for MemorySettings {
    async fn load(&self) -> Result<Settings, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn save(&self, patch: &SettingsPatch) -> Result<Settings, DomainError> {
        self.save_now(patch.clone());
        self.load().await
    }
}

/// A fixed instant: 2026-12-10T12:00:00Z.
pub struct FixedClock;

impl Clock for FixedClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_796_904_000)
    }
}

/// UTC-3, like São Paulo.
pub struct Brazil;

#[async_trait]
impl LocalOffset for Brazil {
    async fn offset(&self) -> Result<UtcOffset, DomainError> {
        UtcOffset::from_hms(-3, 0, 0).map_err(|e| DomainError::external("offset", e))
    }
}

/// Every port, shared by the use cases a test builds.
pub struct World {
    pub feed: Arc<Feed>,
    pub packages: Arc<Packages>,
    pub installer: Arc<Installer>,
    pub settings: Arc<MemorySettings>,
    tracker: UpdateTracker,
    journal: Arc<Journal>,
    current: Version,
}

impl World {
    pub fn new(current: &str) -> Self {
        Self {
            feed: Arc::default(),
            packages: Arc::default(),
            installer: Arc::default(),
            settings: Arc::default(),
            tracker: UpdateTracker::default(),
            journal: Arc::default(),
            current: Version::parse(current).unwrap(),
        }
    }

    pub fn now(&self) -> SystemTime {
        FixedClock.now()
    }

    /// As if a check had found these releases.
    pub fn found(&self, tags: &[(&str, bool)]) {
        let releases = tags.iter().filter_map(|(t, p)| release(t, *p));
        self.tracker.begin_check().unwrap();
        self.tracker
            .finish_check(Ok(LatestReleases::pick(releases, ARCH)), self.now());
    }

    pub fn deps(&self) -> UpdatesDeps {
        UpdatesDeps {
            feed: Some(self.feed.clone()),
            web: None,
            fetcher: self.packages.clone(),
            unpacker: self.packages.clone(),
            installer: self.installer.clone(),
            settings: self.settings.clone(),
            clock: Arc::new(FixedClock),
            offset: Arc::new(Brazil),
            tracker: self.tracker.clone(),
            journal: self.journal.clone(),
            current: self.current.clone(),
            arch: ARCH.into(),
        }
    }

    pub fn disabled(&self) -> UpdatesDeps {
        UpdatesDeps {
            feed: None,
            ..self.deps()
        }
    }
}
