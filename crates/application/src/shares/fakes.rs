//! In-memory ports shared by the shares use-case tests.
#![allow(clippy::unwrap_used)]

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::{Credentials, User, UserRepository, Username};
use lar_domain::files::RelativePath;
use lar_domain::shares::{
    IncludeChange, SambaConfig, SambaService, SambaUsers, Share, ShareFolders, ShareId, ShareName, ShareSpec,
    ShareStore, SmbPassword, TimeMachine,
};

use super::SharesCoordinator;

/// A share spec for tests; panics on invalid input.
pub fn spec(name: &str, path: &str, users: &[&str]) -> ShareSpec {
    ShareSpec::new(
        ShareName::parse(name).unwrap(),
        RelativePath::parse(path).unwrap(),
        false,
        false,
        users.iter().map(|u| Username::parse(u).unwrap()).collect(),
    )
    .unwrap()
}

/// Every fake port, wired together.
pub struct World {
    pub store: Arc<MemoryShares>,
    pub config: Arc<FakeConfig>,
    pub service: Arc<FakeService>,
    pub samba_users: Arc<FakeSambaUsers>,
    coordinator: SharesCoordinator,
}

impl World {
    /// Samba installed, running, and included from smb.conf.
    pub fn new() -> Self {
        Self::build(true)
    }

    pub fn without_samba() -> Self {
        Self::build(false)
    }

    fn build(installed: bool) -> Self {
        let store = Arc::new(MemoryShares::default());
        let config = Arc::new(FakeConfig::default());
        config.set_included(true);
        let service = Arc::new(FakeService {
            installed,
            ..FakeService::default()
        });
        let coordinator = SharesCoordinator::new(
            store.clone(),
            Arc::new(FakeFolders),
            config.clone(),
            service.clone(),
        );
        Self {
            store,
            config,
            service,
            samba_users: Arc::new(FakeSambaUsers::default()),
            coordinator,
        }
    }

    /// Validation and installs take a moment, so unserialised changes would overlap.
    pub fn slow(self) -> Self {
        self.config.slow.store(true, Ordering::SeqCst);
        self
    }

    pub fn coordinator(&self) -> SharesCoordinator {
        self.coordinator.clone()
    }

    pub fn users(&self) -> Arc<dyn UserRepository> {
        Arc::new(FakeUsers)
    }

    /// Saves a share directly, skipping every check.
    pub fn add_share(&self, name: &str, path: &str, users: &[&str]) -> ShareId {
        self.store.insert_now(spec(name, path, users)).id
    }
}

/// Shares in memory. Does not enforce unique names, so tests see what the
/// use cases (and their lock) guarantee on their own.
#[derive(Default)]
pub struct MemoryShares {
    state: Mutex<(Vec<Share>, i64, Option<TimeMachine>)>,
}

impl MemoryShares {
    fn insert_now(&self, spec: ShareSpec) -> Share {
        let mut state = self.state.lock().unwrap();
        state.1 += 1;
        let share = Share {
            id: ShareId(state.1),
            spec,
        };
        state.0.push(share.clone());
        share
    }

    /// Saved names, sorted without case like the real store.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .state
            .lock()
            .unwrap()
            .0
            .iter()
            .map(|s| s.spec.name().to_string())
            .collect();
        names.sort_by_key(|n| n.to_lowercase());
        names
    }

    pub fn time_machine_now(&self) -> TimeMachine {
        self.state.lock().unwrap().2.clone().unwrap_or_default()
    }
}

#[async_trait]
impl ShareStore for MemoryShares {
    async fn list(&self) -> Result<Vec<Share>, DomainError> {
        let mut shares = self.state.lock().unwrap().0.clone();
        shares.sort_by_key(|s| s.spec.name().as_str().to_lowercase());
        Ok(shares)
    }
    async fn insert(&self, spec: &ShareSpec) -> Result<Share, DomainError> {
        Ok(self.insert_now(spec.clone()))
    }
    async fn update(&self, share: &Share) -> Result<(), DomainError> {
        let mut state = self.state.lock().unwrap();
        let slot = state.0.iter_mut().find(|s| s.id == share.id);
        *slot.ok_or_else(|| DomainError::NotFound("share".into()))? = share.clone();
        Ok(())
    }
    async fn delete(&self, id: ShareId) -> Result<(), DomainError> {
        self.state.lock().unwrap().0.retain(|s| s.id != id);
        Ok(())
    }
    async fn time_machine(&self) -> Result<TimeMachine, DomainError> {
        Ok(self.time_machine_now())
    }
    async fn save_time_machine(&self, time_machine: &TimeMachine) -> Result<(), DomainError> {
        self.state.lock().unwrap().2 = Some(time_machine.clone());
        Ok(())
    }
}

/// `Media`, `Docs` and `TimeMachine` exist under `/root`; `Escape` links outside.
pub struct FakeFolders;

#[async_trait]
impl ShareFolders for FakeFolders {
    async fn resolve(&self, path: &RelativePath) -> Result<String, DomainError> {
        match path.as_str() {
            "Media" | "Docs" | "TimeMachine" => Ok(format!("/root/{path}")),
            // The root itself, and a link that leads back to it.
            "" | "RootLink" => Ok("/root".into()),
            "Escape" => Err(DomainError::Forbidden),
            _ => Err(DomainError::NotFound(path.to_string())),
        }
    }
}

/// Records validations and installs; can refuse the next file.
#[derive(Default)]
pub struct FakeConfig {
    installed: Mutex<Vec<String>>,
    validations: AtomicUsize,
    reject: AtomicBool,
    fail_install: AtomicBool,
    included: AtomicBool,
    include_writes: AtomicUsize,
    fail_include: AtomicBool,
    slow: AtomicBool,
    in_flight: AtomicUsize,
    max_parallel: AtomicUsize,
}

impl FakeConfig {
    pub fn set_included(&self, yes: bool) {
        self.included.store(yes, Ordering::SeqCst);
    }

    /// Makes `install` fail until called again with `false`.
    pub fn fail_install(&self, fail: bool) {
        self.fail_install.store(fail, Ordering::SeqCst);
    }

    /// `smb.conf` cannot be found, so adding the include fails.
    pub fn fail_include(&self, yes: bool) {
        self.fail_include.store(yes, Ordering::SeqCst);
    }

    /// How many times `smb.conf` was rewritten.
    pub fn include_writes(&self) -> usize {
        self.include_writes.load(Ordering::SeqCst)
    }

    pub fn reject_next(&self) {
        self.reject.store(true, Ordering::SeqCst);
    }

    pub fn last_installed(&self) -> Option<String> {
        self.installed.lock().unwrap().last().cloned()
    }

    pub fn validations(&self) -> usize {
        self.validations.load(Ordering::SeqCst)
    }

    /// Most validations/installs ever running at the same time.
    pub fn max_parallel(&self) -> usize {
        self.max_parallel.load(Ordering::SeqCst)
    }

    async fn busy(&self) {
        let now = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
        self.max_parallel.fetch_max(now, Ordering::SeqCst);
        if self.slow.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        self.in_flight.fetch_sub(1, Ordering::SeqCst);
    }
}

#[async_trait]
impl SambaConfig for FakeConfig {
    async fn validate(&self, _text: &str) -> Result<(), DomainError> {
        self.busy().await;
        self.validations.fetch_add(1, Ordering::SeqCst);
        if self.reject.swap(false, Ordering::SeqCst) {
            return Err(DomainError::Invalid("Samba refused the configuration".into()));
        }
        Ok(())
    }
    async fn install(&self, text: &str) -> Result<(), DomainError> {
        self.busy().await;
        if self.fail_install.load(Ordering::SeqCst) {
            return Err(DomainError::external("include file", "disk full"));
        }
        self.installed.lock().unwrap().push(text.to_owned());
        Ok(())
    }
    fn path(&self) -> &str {
        "/etc/samba/lar.conf"
    }
    async fn is_included(&self) -> Result<bool, DomainError> {
        Ok(self.included.load(Ordering::SeqCst))
    }
    async fn add_include(&self) -> Result<IncludeChange, DomainError> {
        if self.fail_include.load(Ordering::SeqCst) {
            return Err(DomainError::NotFound("/etc/samba/smb.conf".into()));
        }
        if self.included.load(Ordering::SeqCst) {
            return Ok(IncludeChange::AlreadyPresent);
        }
        self.busy().await;
        self.include_writes.fetch_add(1, Ordering::SeqCst);
        self.included.store(true, Ordering::SeqCst);
        Ok(IncludeChange::Added)
    }
}

/// Samba's server: installed or not, counts reloads.
#[derive(Default)]
pub struct FakeService {
    installed: bool,
    reloads: AtomicUsize,
    restarts: AtomicUsize,
    fail_reload: AtomicBool,
    closed: Mutex<Vec<String>>,
    fail_restart: AtomicBool,
}

impl FakeService {
    /// Shares whose connections were closed, in order.
    pub fn closed(&self) -> Vec<String> {
        self.closed.lock().unwrap().clone()
    }

    pub fn reloads(&self) -> usize {
        self.reloads.load(Ordering::SeqCst)
    }

    pub fn fail_reload(&self) {
        self.fail_reload.store(true, Ordering::SeqCst);
    }

    pub fn restarts(&self) -> usize {
        self.restarts.load(Ordering::SeqCst)
    }

    pub fn fail_restart(&self) {
        self.fail_restart.store(true, Ordering::SeqCst);
    }
}

#[async_trait]
impl SambaService for FakeService {
    async fn installed(&self) -> bool {
        self.installed
    }
    async fn running(&self) -> bool {
        self.installed
    }
    async fn reload(&self) -> Result<(), DomainError> {
        self.reloads.fetch_add(1, Ordering::SeqCst);
        if self.fail_reload.load(Ordering::SeqCst) {
            return Err(DomainError::external("smbcontrol", "smbd not running"));
        }
        Ok(())
    }
    async fn close_share(&self, name: &str) -> Result<(), DomainError> {
        self.closed.lock().unwrap().push(name.to_owned());
        Ok(())
    }
    async fn restart(&self) -> Result<(), DomainError> {
        self.restarts.fetch_add(1, Ordering::SeqCst);
        if self.fail_restart.load(Ordering::SeqCst) {
            return Err(DomainError::external("systemctl", "smbd failed to start"));
        }
        Ok(())
    }
}

/// Records whose password was set.
#[derive(Default)]
pub struct FakeSambaUsers(Mutex<Vec<String>>);

impl FakeSambaUsers {
    pub fn set_for(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

#[async_trait]
impl SambaUsers for FakeSambaUsers {
    async fn set_password(&self, user: &Username, _password: &SmbPassword) -> Result<(), DomainError> {
        self.0.lock().unwrap().push(user.to_string());
        Ok(())
    }
}

/// Knows `lucas` and `ana`.
pub struct FakeUsers;

#[async_trait]
impl UserRepository for FakeUsers {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(true)
    }
    async fn create_first(&self, _: &Username, _: &str) -> Result<User, DomainError> {
        Err(DomainError::Conflict("already set up".into()))
    }
    async fn find_credentials(&self, username: &Username) -> Result<Option<Credentials>, DomainError> {
        Ok(
            matches!(username.as_str(), "lucas" | "ana" | "-rf").then(|| Credentials {
                user: User {
                    id: 1,
                    username: username.clone(),
                    role: lar_domain::auth::Role::Admin,
                },
                password_hash: String::new(),
            }),
        )
    }
}
