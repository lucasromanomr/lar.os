use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use futures_util::lock::{Mutex as AsyncMutex, MutexGuard};
use lar_domain::DomainError;
use lar_domain::remote_mounts::{
    MountStatus, MountTable, NetworkMounter, RemoteMount, RemoteMountId, RemoteMountRepository,
};

/// A saved mount together with how it is doing now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteMountView {
    pub mount: RemoteMount,
    pub status: MountStatus,
}

/// The ports and shared state every remote-mount use case works with.
///
/// Cloning is cheap and shares the lock and the error memory, so the
/// composition root builds one and hands clones to each use case.
#[derive(Clone)]
pub struct RemoteMountDeps {
    pub(super) repo: Arc<dyn RemoteMountRepository>,
    mounter: Arc<dyn NetworkMounter>,
    table: Arc<dyn MountTable>,
    // Async: held while `mount`/`umount` run. Separate from the disks
    // feature's lock on purpose: a dead NAS must not hold up USB mounts.
    // Folder names cannot clash between the two because each mount claims a
    // brand-new directory with an atomic `create_dir`.
    lock: Arc<AsyncMutex<()>>,
    errors: LastErrors,
}

impl std::fmt::Debug for RemoteMountDeps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoteMountDeps").finish_non_exhaustive()
    }
}

/// Why the last mount attempt of each entry failed. In memory only: after a
/// restart the background auto-mount fills it again.
#[derive(Debug, Clone, Default)]
struct LastErrors(Arc<Mutex<HashMap<RemoteMountId, String>>>);

impl LastErrors {
    // The map is a cache of messages; a panic elsewhere cannot leave it half-written,
    // so a poisoned lock is simply taken over.
    fn with<T>(&self, f: impl FnOnce(&mut HashMap<RemoteMountId, String>) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn get(&self, id: RemoteMountId) -> Option<String> {
        self.with(|m| m.get(&id).cloned())
    }

    fn set(&self, id: RemoteMountId, e: String) {
        self.with(|m| m.insert(id, e));
    }

    fn clear(&self, id: RemoteMountId) {
        self.with(|m| m.remove(&id));
    }
}

impl RemoteMountDeps {
    /// Wires the ports; the lock and error memory start empty.
    pub fn new(
        repo: Arc<dyn RemoteMountRepository>,
        mounter: Arc<dyn NetworkMounter>,
        table: Arc<dyn MountTable>,
    ) -> Self {
        Self {
            repo,
            mounter,
            table,
            lock: Arc::default(),
            errors: LastErrors::default(),
        }
    }

    /// Serialises every action that mounts, unmounts or rewrites an entry.
    pub(super) async fn acquire(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().await
    }

    /// Whether the helper for each kind is installed: `(smb, nfs)`.
    pub(super) async fn helpers(&self) -> (bool, bool) {
        use lar_domain::remote_mounts::ShareKind;
        (
            self.mounter.helper_installed(ShareKind::Smb).await,
            self.mounter.helper_installed(ShareKind::Nfs).await,
        )
    }

    /// The live status of one mount.
    pub(super) async fn view(&self, mount: RemoteMount) -> Result<RemoteMountView, DomainError> {
        let kind = mount.spec.kind();
        let live = self.table.mounted(kind).await?;
        let helper = self.mounter.helper_installed(kind).await;
        let status = MountStatus::resolve(&mount, &live, helper, self.errors.get(mount.id).as_deref());
        Ok(RemoteMountView { mount, status })
    }

    /// Statuses for many mounts, reading the mount table once per kind.
    pub(super) async fn views(&self, mounts: Vec<RemoteMount>) -> Result<Vec<RemoteMountView>, DomainError> {
        use lar_domain::remote_mounts::ShareKind;
        let (smb, nfs) = self.helpers().await;
        let live_smb = self.table.mounted(ShareKind::Smb).await?;
        let live_nfs = self.table.mounted(ShareKind::Nfs).await?;
        Ok(mounts
            .into_iter()
            .map(|mount| {
                let (live, helper) = match mount.spec.kind() {
                    ShareKind::Smb => (&live_smb, smb),
                    ShareKind::Nfs => (&live_nfs, nfs),
                };
                let status = MountStatus::resolve(&mount, live, helper, self.errors.get(mount.id).as_deref());
                RemoteMountView { mount, status }
            })
            .collect())
    }

    /// Mounts `mount`; the caller holds the lock. A failed attempt is not an
    /// error of this call: it is remembered and shows up in the status.
    pub(super) async fn mount_now(&self, mount: RemoteMount) -> Result<RemoteMountView, DomainError> {
        let current = self.view(mount).await?;
        if current.status.is_mounted() {
            return Err(DomainError::Conflict(format!(
                "{} is already mounted",
                current.mount.spec.name
            )));
        }
        let mut mount = current.mount;
        match self.mounter.mount(&mount, mount.mount_point.as_deref()).await {
            Ok(at) => {
                if let Err(e) = self.repo.set_mount_point(mount.id, Some(&at)).await {
                    // Unrecorded mounts would be invisible to unmount and delete: take it down again.
                    let _ = self.mounter.unmount(&at, true).await;
                    return Err(e);
                }
                self.errors.clear(mount.id);
                mount.mount_point = Some(at);
            }
            Err(e) => {
                tracing::warn!(name = %mount.spec.name, host = %mount.spec.host, error = %e, "remote mount failed");
                self.repo.set_mount_point(mount.id, None).await?;
                self.errors.set(mount.id, e.to_string());
                mount.mount_point = None;
            }
        }
        self.view(mount).await
    }

    /// Unmounts `mount`; the caller holds the lock. `Conflict` when it is not mounted.
    pub(super) async fn unmount_now(
        &self,
        mount: RemoteMount,
        force: bool,
    ) -> Result<RemoteMountView, DomainError> {
        let mut current = self.view(mount).await?;
        let MountStatus::Mounted(at) = &current.status else {
            return Err(DomainError::Conflict(format!(
                "{} is not mounted",
                current.mount.spec.name
            )));
        };
        self.mounter.unmount(at, force).await?;
        self.repo.set_mount_point(current.mount.id, None).await?;
        self.errors.clear(current.mount.id);
        current.mount.mount_point = None;
        self.view(current.mount).await
    }

    /// Forgets the last error of a deleted entry.
    pub(super) fn forget(&self, id: RemoteMountId) {
        self.errors.clear(id);
    }
}
