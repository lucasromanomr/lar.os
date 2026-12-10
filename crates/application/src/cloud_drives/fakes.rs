//! Fake ports for the use-case tests.
#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::cloud_drives::{
    AuthCallback, AuthorizationPrompt, Authorizer, CloudConfigStore, CloudDrive, CloudDriveId,
    CloudDriveRepository, CloudDriveSpec, CloudMounter, CloudProvider, OAuthClient, OAuthToken,
    PendingAuthorization, ProcessState,
};

use super::CloudDriveDeps;

pub const TOKEN: &str = r#"{"access_token":"ya29.x","refresh_token":"1//y"}"#;
pub const ANSWER: &str = "http://127.0.0.1:53682/?state=st&code=4/abc";

pub fn spec(name: &str) -> CloudDriveSpec {
    let client = OAuthClient::parse("id.apps.googleusercontent.com", "GOCSPX-s").unwrap();
    CloudDriveSpec::parse(name, CloudProvider::GoogleDrive, Some(client), false, true).unwrap()
}

#[derive(Default)]
pub struct Repo(Mutex<Vec<CloudDrive>>);

impl Repo {
    pub fn seed(&self, spec: CloudDriveSpec, at: Option<&str>) -> CloudDrive {
        let mut rows = self.0.lock().unwrap();
        let d = CloudDrive {
            id: rows.len() as i64 + 1,
            spec,
            mount_point: at.map(PathBuf::from),
        };
        rows.push(d.clone());
        d
    }
    pub fn all(&self) -> Vec<CloudDrive> {
        self.0.lock().unwrap().clone()
    }
}

fn not_found() -> DomainError {
    DomainError::NotFound("cloud drive".into())
}

#[async_trait]
impl CloudDriveRepository for Repo {
    async fn list(&self) -> Result<Vec<CloudDrive>, DomainError> {
        Ok(self.all())
    }
    async fn get(&self, id: CloudDriveId) -> Result<CloudDrive, DomainError> {
        self.all().into_iter().find(|d| d.id == id).ok_or_else(not_found)
    }
    async fn insert(&self, spec: &CloudDriveSpec) -> Result<CloudDrive, DomainError> {
        if self.all().iter().any(|d| d.spec.name == spec.name) {
            return Err(DomainError::Conflict("name taken".into()));
        }
        Ok(self.seed(spec.clone(), None))
    }
    async fn update(&self, id: CloudDriveId, spec: &CloudDriveSpec) -> Result<CloudDrive, DomainError> {
        let mut rows = self.0.lock().unwrap();
        if rows.iter().any(|d| d.id != id && d.spec.name == spec.name) {
            return Err(DomainError::Conflict("name taken".into()));
        }
        let row = rows.iter_mut().find(|d| d.id == id).ok_or_else(not_found)?;
        row.spec = spec.clone();
        Ok(row.clone())
    }
    async fn set_mount_point(&self, id: CloudDriveId, at: Option<&Path>) -> Result<(), DomainError> {
        if let Some(d) = self.0.lock().unwrap().iter_mut().find(|d| d.id == id) {
            d.mount_point = at.map(Path::to_path_buf);
        }
        Ok(())
    }
    async fn delete(&self, id: CloudDriveId) -> Result<(), DomainError> {
        let mut rows = self.0.lock().unwrap();
        let before = rows.len();
        rows.retain(|d| d.id != id);
        if rows.len() == before {
            Err(not_found())
        } else {
            Ok(())
        }
    }
}

/// rclone config files in memory.
#[derive(Default)]
pub struct Configs(Mutex<HashMap<CloudDriveId, String>>);

impl Configs {
    pub fn text(&self, id: CloudDriveId) -> Option<String> {
        self.0.lock().unwrap().get(&id).cloned()
    }
    pub fn connect(&self, id: CloudDriveId) {
        self.0.lock().unwrap().insert(id, "[lar]\n".into());
    }
}

#[async_trait]
impl CloudConfigStore for Configs {
    async fn exists(&self, id: CloudDriveId) -> Result<bool, DomainError> {
        Ok(self.0.lock().unwrap().contains_key(&id))
    }
    async fn write(&self, id: CloudDriveId, text: &str) -> Result<(), DomainError> {
        self.0.lock().unwrap().insert(id, text.to_owned());
        Ok(())
    }
    async fn remove(&self, id: CloudDriveId) -> Result<(), DomainError> {
        self.0.lock().unwrap().remove(&id);
        Ok(())
    }
}

/// Mounts under `/DATA/Volumes/<name>`; a drive named `Broken` fails.
#[derive(Default)]
pub struct Mounter {
    pub missing: Mutex<Vec<&'static str>>,
    live: Mutex<Vec<PathBuf>>,
    processes: Mutex<HashMap<CloudDriveId, ProcessState>>,
    calls: Mutex<Vec<String>>,
    busy: Mutex<bool>,
    delay: Mutex<Option<Duration>>,
}

impl Mounter {
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
    pub fn set_busy(&self, busy: bool) {
        *self.busy.lock().unwrap() = busy;
    }
    pub fn set_delay(&self, d: Duration) {
        *self.delay.lock().unwrap() = Some(d);
    }
    /// A drive mounted with a running process.
    pub fn set_running(&self, id: CloudDriveId, at: &str) {
        self.live.lock().unwrap().push(at.into());
        self.processes.lock().unwrap().insert(id, ProcessState::Running);
    }
    /// A dead FUSE mount: in the table, no process.
    pub fn set_stale(&self, at: &str) {
        self.live.lock().unwrap().push(at.into());
    }
    pub fn set_process(&self, id: CloudDriveId, state: ProcessState) {
        self.processes.lock().unwrap().insert(id, state);
    }
}

#[async_trait]
impl CloudMounter for Mounter {
    async fn missing_helpers(&self) -> Vec<&'static str> {
        self.missing.lock().unwrap().clone()
    }
    async fn live_mounts(&self) -> Result<Vec<PathBuf>, DomainError> {
        Ok(self.live.lock().unwrap().clone())
    }
    fn process_state(&self, id: CloudDriveId) -> ProcessState {
        self.processes
            .lock()
            .unwrap()
            .get(&id)
            .cloned()
            .unwrap_or_default()
    }
    async fn mount(&self, drive: &CloudDrive, reuse: Option<&Path>) -> Result<PathBuf, DomainError> {
        let delay = *self.delay.lock().unwrap();
        if let Some(d) = delay {
            tokio::time::sleep(d).await;
        }
        self.calls.lock().unwrap().push(format!(
            "mount {} reuse={}",
            drive.spec.name,
            reuse.map(|p| p.display().to_string()).unwrap_or_default()
        ));
        if let Some(first) = self.missing.lock().unwrap().first() {
            return Err(DomainError::Unavailable(first));
        }
        if drive.spec.name.as_str() == "Broken" {
            return Err(DomainError::external(
                "rclone",
                "couldn't fetch token: invalid_grant",
            ));
        }
        let at = PathBuf::from("/DATA/Volumes").join(drive.spec.name.as_str());
        self.set_running(drive.id, &at.to_string_lossy());
        Ok(at)
    }
    async fn unmount(&self, id: CloudDriveId, at: &Path, force: bool) -> Result<(), DomainError> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("unmount {} force={force}", at.display()));
        if *self.busy.lock().unwrap() && !force {
            return Err(DomainError::Conflict("busy".into()));
        }
        self.live.lock().unwrap().retain(|p| p != at);
        self.processes.lock().unwrap().remove(&id);
        Ok(())
    }
}

/// Sign-ins with state `st`; the code `bad` is refused.
#[derive(Default)]
pub struct Auth {
    pub begun: AtomicUsize,
    pub dropped: Arc<AtomicUsize>,
    pub clients: Mutex<Vec<Option<String>>>,
}

#[derive(Debug)]
struct Pending {
    prompt: AuthorizationPrompt,
    dropped: Arc<AtomicUsize>,
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.dropped.fetch_add(1, Ordering::SeqCst);
    }
}

#[async_trait]
impl PendingAuthorization for Pending {
    fn prompt(&self) -> &AuthorizationPrompt {
        &self.prompt
    }
    async fn complete(self: Box<Self>, callback: &AuthCallback) -> Result<OAuthToken, DomainError> {
        if callback.query().contains("code=bad") {
            return Err(DomainError::Invalid("Google did not accept the sign-in".into()));
        }
        OAuthToken::parse(TOKEN)
    }
}

#[async_trait]
impl Authorizer for Auth {
    async fn begin(
        &self,
        _: CloudProvider,
        client: Option<&OAuthClient>,
    ) -> Result<Box<dyn PendingAuthorization>, DomainError> {
        self.begun.fetch_add(1, Ordering::SeqCst);
        self.clients
            .lock()
            .unwrap()
            .push(client.map(|c| c.id().to_owned()));
        Ok(Box::new(Pending {
            prompt: AuthorizationPrompt {
                auth_url: "https://accounts.google.com/o/oauth2/auth?state=st".into(),
                state: "st".into(),
                expires_in: Duration::from_secs(600),
            },
            dropped: self.dropped.clone(),
        }))
    }
}

/// Every fake, plus the deps built from them.
pub struct Fixture {
    pub repo: Arc<Repo>,
    pub configs: Arc<Configs>,
    pub mounter: Arc<Mounter>,
    pub auth: Arc<Auth>,
    deps: CloudDriveDeps,
}

impl Fixture {
    pub fn new() -> Self {
        let (repo, configs, mounter, auth) = (
            Arc::new(Repo::default()),
            Arc::new(Configs::default()),
            Arc::new(Mounter::default()),
            Arc::new(Auth::default()),
        );
        let deps = CloudDriveDeps::new(repo.clone(), configs.clone(), mounter.clone(), auth.clone());
        Self {
            repo,
            configs,
            mounter,
            auth,
            deps,
        }
    }

    pub fn deps(&self) -> CloudDriveDeps {
        self.deps.clone()
    }

    /// A saved drive with an account connected.
    pub fn connected(&self, name: &str, at: Option<&str>) -> CloudDrive {
        let d = self.repo.seed(spec(name), at);
        self.configs.connect(d.id);
        d
    }

    pub fn dropped(&self) -> usize {
        self.auth.dropped.load(Ordering::SeqCst)
    }
}
