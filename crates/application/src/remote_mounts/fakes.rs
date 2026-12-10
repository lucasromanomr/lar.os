//! In-memory ports shared by the tests of this feature.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::remote_mounts::{
    MountTable, NetworkMounter, RemoteMount, RemoteMountId, RemoteMountInput, RemoteMountRepository,
    RemoteMountSpec, Secret, ShareKind,
};

use super::RemoteMountDeps;

pub fn smb_spec(name: &str) -> RemoteMountSpec {
    RemoteMountSpec::parse(RemoteMountInput {
        name: name.into(),
        kind: ShareKind::Smb,
        host: "nas.local".into(),
        share: "Photos".into(),
        username: Some("lucas".into()),
        password: Some(Secret::parse("pw").unwrap()),
        version: None,
        read_only: false,
        auto_mount: true,
    })
    .unwrap()
}

pub fn nfs_spec(name: &str) -> RemoteMountSpec {
    RemoteMountSpec::parse(RemoteMountInput {
        name: name.into(),
        kind: ShareKind::Nfs,
        host: "nas.local".into(),
        share: "/srv".into(),
        username: None,
        password: None,
        version: None,
        read_only: false,
        auto_mount: true,
    })
    .unwrap()
}

#[derive(Default)]
pub struct FakeRepo {
    rows: Mutex<Vec<RemoteMount>>,
    vanish_on_get: Mutex<Option<RemoteMountId>>,
}

impl FakeRepo {
    pub fn seed(&self, spec: RemoteMountSpec, at: Option<&str>) -> RemoteMount {
        let mut rows = self.rows.lock().unwrap();
        let m = RemoteMount {
            id: rows.len() as i64 + 1,
            spec,
            mount_point: at.map(PathBuf::from),
        };
        rows.push(m.clone());
        m
    }

    pub fn all(&self) -> Vec<RemoteMount> {
        self.rows.lock().unwrap().clone()
    }

    /// The next `get` of `id` finds it deleted, as if a user removed it meanwhile.
    pub fn remove_on_get(&self, id: RemoteMountId) {
        *self.vanish_on_get.lock().unwrap() = Some(id);
    }

    fn name_taken(rows: &[RemoteMount], spec: &RemoteMountSpec, except: Option<RemoteMountId>) -> bool {
        rows.iter()
            .any(|r| r.spec.name == spec.name && Some(r.id) != except)
    }
}

#[async_trait]
impl RemoteMountRepository for FakeRepo {
    async fn list(&self) -> Result<Vec<RemoteMount>, DomainError> {
        Ok(self.all())
    }
    async fn get(&self, id: RemoteMountId) -> Result<RemoteMount, DomainError> {
        if self.vanish_on_get.lock().unwrap().take() == Some(id) {
            self.rows.lock().unwrap().retain(|r| r.id != id);
        }
        self.all()
            .into_iter()
            .find(|r| r.id == id)
            .ok_or_else(|| DomainError::NotFound("remote mount".into()))
    }
    async fn insert(&self, spec: &RemoteMountSpec) -> Result<RemoteMount, DomainError> {
        if Self::name_taken(&self.all(), spec, None) {
            return Err(DomainError::Conflict("name taken".into()));
        }
        Ok(self.seed(spec.clone(), None))
    }
    async fn update(&self, id: RemoteMountId, spec: &RemoteMountSpec) -> Result<RemoteMount, DomainError> {
        let mut rows = self.rows.lock().unwrap();
        if Self::name_taken(&rows, spec, Some(id)) {
            return Err(DomainError::Conflict("name taken".into()));
        }
        let row = rows
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or_else(|| DomainError::NotFound("remote mount".into()))?;
        row.spec = spec.clone();
        Ok(row.clone())
    }
    async fn set_mount_point(&self, id: RemoteMountId, at: Option<&Path>) -> Result<(), DomainError> {
        let mut rows = self.rows.lock().unwrap();
        if let Some(r) = rows.iter_mut().find(|r| r.id == id) {
            r.mount_point = at.map(Path::to_path_buf);
        }
        Ok(())
    }
    async fn delete(&self, id: RemoteMountId) -> Result<(), DomainError> {
        let mut rows = self.rows.lock().unwrap();
        let before = rows.len();
        rows.retain(|r| r.id != id);
        if rows.len() == before {
            return Err(DomainError::NotFound("remote mount".into()));
        }
        Ok(())
    }
}

/// Mounter and mount table in one: mounting adds to the live table.
pub struct FakeMounter {
    calls: Mutex<Vec<String>>,
    live: Mutex<Vec<(ShareKind, PathBuf)>>,
    helpers: Mutex<(bool, bool)>,
    fail: Mutex<Option<String>>,
    busy: Mutex<bool>,
    delay: Mutex<Duration>,
}

impl FakeMounter {
    fn new() -> Self {
        Self {
            calls: Mutex::default(),
            live: Mutex::default(),
            helpers: Mutex::new((true, true)),
            fail: Mutex::default(),
            busy: Mutex::default(),
            delay: Mutex::default(),
        }
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
    pub fn set_live(&self, kind: ShareKind, at: &str) {
        self.live.lock().unwrap().push((kind, at.into()));
    }
    pub fn set_helper(&self, kind: ShareKind, installed: bool) {
        let mut h = self.helpers.lock().unwrap();
        match kind {
            ShareKind::Smb => h.0 = installed,
            ShareKind::Nfs => h.1 = installed,
        }
    }
    pub fn fail_with(&self, message: &str) {
        *self.fail.lock().unwrap() = Some(message.into());
    }
    pub fn set_busy(&self, busy: bool) {
        *self.busy.lock().unwrap() = busy;
    }
    pub fn set_delay(&self, d: Duration) {
        *self.delay.lock().unwrap() = d;
    }
}

#[async_trait]
impl NetworkMounter for FakeMounter {
    async fn helper_installed(&self, kind: ShareKind) -> bool {
        let h = *self.helpers.lock().unwrap();
        match kind {
            ShareKind::Smb => h.0,
            ShareKind::Nfs => h.1,
        }
    }

    async fn mount(&self, mount: &RemoteMount, reuse: Option<&Path>) -> Result<PathBuf, DomainError> {
        let delay = *self.delay.lock().unwrap();
        tokio::time::sleep(delay).await;
        let kind = mount.spec.kind();
        if !self.helper_installed(kind).await {
            return Err(DomainError::Unavailable(kind.helper()));
        }
        let call = match reuse {
            Some(r) => format!("mount {} reuse={}", mount.spec.name, r.display()),
            None => format!("mount {}", mount.spec.name),
        };
        self.calls.lock().unwrap().push(call);
        if let Some(e) = self.fail.lock().unwrap().clone() {
            return Err(DomainError::external("mount", e));
        }
        let at = PathBuf::from("/DATA/Volumes").join(mount.spec.name.as_str());
        self.live.lock().unwrap().push((kind, at.clone()));
        Ok(at)
    }

    async fn unmount(&self, at: &Path, force: bool) -> Result<(), DomainError> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("unmount {} force={force}", at.display()));
        if *self.busy.lock().unwrap() && !force {
            return Err(DomainError::Conflict("the share is in use".into()));
        }
        self.live.lock().unwrap().retain(|(_, p)| p != at);
        Ok(())
    }
}

#[async_trait]
impl MountTable for FakeMounter {
    async fn mounted(&self, kind: ShareKind) -> Result<Vec<PathBuf>, DomainError> {
        Ok(self
            .live
            .lock()
            .unwrap()
            .iter()
            .filter(|(k, _)| *k == kind)
            .map(|(_, p)| p.clone())
            .collect())
    }
}

pub struct Fixture {
    pub repo: Arc<FakeRepo>,
    pub mounter: Arc<FakeMounter>,
    deps: RemoteMountDeps,
}

impl Fixture {
    pub fn new() -> Self {
        let repo = Arc::new(FakeRepo::default());
        let mounter = Arc::new(FakeMounter::new());
        let deps = RemoteMountDeps::new(repo.clone(), mounter.clone(), mounter.clone());
        Self { repo, mounter, deps }
    }

    /// Clones share the lock and error memory, like the composition root's.
    pub fn deps(&self) -> RemoteMountDeps {
        self.deps.clone()
    }
}
