use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use futures_util::lock::{Mutex as AsyncMutex, MutexGuard};
use lar_domain::DomainError;
use lar_domain::cloud_drives::{
    Authorizer, CloudConfigStore, CloudDrive, CloudDriveId, CloudDrivePatch, CloudDriveRepository,
    CloudDriveStatus, CloudMounter, OAuthClient, StatusInputs,
};

use super::sign_in::SignIns;

/// A saved drive together with how it is doing now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudDriveView {
    pub drive: CloudDrive,
    pub status: CloudDriveStatus,
}

/// The ports and shared state every cloud-drive use case works with.
///
/// Cloning is cheap and shares the lock, the error memory and the sign-in
/// slot, so the composition root builds one and hands clones to each use case.
#[derive(Clone)]
pub struct CloudDriveDeps {
    pub(super) repo: Arc<dyn CloudDriveRepository>,
    pub(super) configs: Arc<dyn CloudConfigStore>,
    pub(super) authorizer: Arc<dyn Authorizer>,
    mounter: Arc<dyn CloudMounter>,
    // Async: held while rclone mounts or unmounts. Separate from the USB and
    // network-share locks: a slow Google answer must not hold those up.
    lock: Arc<AsyncMutex<()>>,
    errors: LastErrors,
    pub(super) sign_ins: SignIns,
}

impl std::fmt::Debug for CloudDriveDeps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudDriveDeps").finish_non_exhaustive()
    }
}

/// Why the last mount attempt of each drive failed. In memory only: after a
/// restart the background auto-mount fills it again.
#[derive(Debug, Clone, Default)]
struct LastErrors(Arc<Mutex<HashMap<CloudDriveId, String>>>);

impl LastErrors {
    // A cache of messages; a panic elsewhere cannot leave it half-written.
    fn with<T>(&self, f: impl FnOnce(&mut HashMap<CloudDriveId, String>) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl CloudDriveDeps {
    /// Wires the ports; the lock, error memory and sign-in slot start empty.
    pub fn new(
        repo: Arc<dyn CloudDriveRepository>,
        configs: Arc<dyn CloudConfigStore>,
        mounter: Arc<dyn CloudMounter>,
        authorizer: Arc<dyn Authorizer>,
    ) -> Self {
        Self {
            repo,
            configs,
            authorizer,
            mounter,
            lock: Arc::default(),
            errors: LastErrors::default(),
            sign_ins: SignIns::default(),
        }
    }

    /// Serialises every action that mounts, unmounts or rewrites a drive.
    pub(super) async fn acquire(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().await
    }

    /// Packages that are missing (`rclone`, `fuse3`).
    pub(super) async fn missing_helpers(&self) -> Vec<&'static str> {
        self.mounter.missing_helpers().await
    }

    /// The live status of one drive.
    pub(super) async fn view(&self, drive: CloudDrive) -> Result<CloudDriveView, DomainError> {
        Ok(self.views(vec![drive]).await?.remove(0))
    }

    /// Statuses for many drives, reading the mount table once.
    pub(super) async fn views(&self, drives: Vec<CloudDrive>) -> Result<Vec<CloudDriveView>, DomainError> {
        let missing = self.mounter.missing_helpers().await;
        let live = self.mounter.live_mounts().await?;
        let mut views = Vec::with_capacity(drives.len());
        for drive in drives {
            let process = self.mounter.process_state(drive.id);
            let last_error = self.errors.with(|m| m.get(&drive.id).cloned());
            let status = CloudDriveStatus::resolve(
                &drive,
                StatusInputs {
                    live: &live,
                    missing: &missing,
                    connected: self.configs.exists(drive.id).await?,
                    process: &process,
                    last_error: last_error.as_deref(),
                },
            );
            views.push(CloudDriveView { drive, status });
        }
        Ok(views)
    }

    /// Mounts `drive`; the caller holds the lock. A failed attempt is not an
    /// error of this call: it is remembered and shows up in the status.
    pub(super) async fn mount_now(&self, drive: CloudDrive) -> Result<CloudDriveView, DomainError> {
        let current = self.view(drive).await?;
        let name = &current.drive.spec.name;
        match current.status {
            CloudDriveStatus::Mounted(_) => {
                return Err(DomainError::Conflict(format!("{name} is already mounted")));
            }
            CloudDriveStatus::Mounting => {
                return Err(DomainError::Conflict(format!("{name} is being mounted")));
            }
            CloudDriveStatus::NotConnected => {
                return Err(DomainError::Conflict(format!(
                    "connect an account to {name} first"
                )));
            }
            _ => {}
        }
        let mut drive = current.drive;
        match self.mounter.mount(&drive, drive.mount_point.as_deref()).await {
            Ok(at) => {
                if let Err(e) = self.repo.set_mount_point(drive.id, Some(&at)).await {
                    // An unrecorded mount would be invisible to unmount and delete: take it down again.
                    let _ = self.mounter.unmount(drive.id, &at, true).await;
                    return Err(e);
                }
                self.errors.with(|m| m.remove(&drive.id));
                drive.mount_point = Some(at);
            }
            Err(e) => {
                tracing::warn!(name = %drive.spec.name, error = %e, "cloud drive mount failed");
                self.repo.set_mount_point(drive.id, None).await?;
                self.errors.with(|m| m.insert(drive.id, e.to_string()));
                drive.mount_point = None;
            }
        }
        self.view(drive).await
    }

    /// Unmounts `drive` (mounted, or restarting after a crash); the caller
    /// holds the lock. `Conflict` when it is neither.
    pub(super) async fn unmount_now(
        &self,
        drive: CloudDrive,
        force: bool,
    ) -> Result<CloudDriveView, DomainError> {
        let mut current = self.view(drive).await?;
        let active = matches!(
            current.status,
            CloudDriveStatus::Mounted(_) | CloudDriveStatus::Mounting
        );
        let Some(at) = current.drive.mount_point.clone().filter(|_| active) else {
            return Err(DomainError::Conflict(format!(
                "{} is not mounted",
                current.drive.spec.name
            )));
        };
        self.mounter.unmount(current.drive.id, &at, force).await?;
        self.repo.set_mount_point(current.drive.id, None).await?;
        self.errors.with(|m| m.remove(&current.drive.id));
        current.drive.mount_point = None;
        self.view(current.drive).await
    }

    /// Detaches a dead mount left on the drive's folder without a process
    /// (after a crash of the Lar). Best effort; the caller holds the lock.
    pub(super) async fn clean_stale(&self, drive: &CloudDrive) {
        let Some(at) = drive.mount_point.as_deref() else {
            return;
        };
        let live = self.mounter.live_mounts().await.unwrap_or_default();
        if live.iter().any(|p| p == at)
            && let Err(e) = self.mounter.unmount(drive.id, at, true).await
        {
            tracing::warn!(name = %drive.spec.name, error = %e, "could not detach a dead cloud drive mount");
        }
    }

    /// Forgets the last error of a drive (deleted, or connected again).
    pub(super) fn forget(&self, id: CloudDriveId) {
        self.errors.with(|m| m.remove(&id));
    }

    /// Saves `client` as the drive's OAuth client when one is given and it
    /// differs from the stored one; the caller holds the lock.
    pub(super) async fn adopt_client(
        &self,
        drive: CloudDrive,
        client: Option<OAuthClient>,
    ) -> Result<CloudDrive, DomainError> {
        match client {
            Some(c) if drive.spec.client.as_ref() != Some(&c) => {
                let next = drive.spec.patched(CloudDrivePatch {
                    client: Some(c),
                    ..Default::default()
                })?;
                self.repo.update(drive.id, &next).await
            }
            _ => Ok(drive),
        }
    }
}
