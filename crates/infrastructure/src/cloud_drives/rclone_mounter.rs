//! [`CloudMounter`] with `rclone mount`: one supervised process per mounted
//! drive, under the volumes folder shared with USB disks and network shares.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::cloud_drives::{CloudDrive, CloudDriveId, CloudMounter, ProcessState, mount_args};
use tokio_util::sync::CancellationToken;

use super::helpers::{self, FUSERMOUNT, RCLONE};
use super::rclone_config_dir::RcloneConfigDir;
use super::rclone_process::{DETACH_LIMIT, RcloneLauncher};
use super::supervisor::Supervisor;
use crate::disks::detach::{Detach, detach};
use crate::disks::pinned_dir::{PinnedDir, remove_dir};
use crate::remote_mounts::ProcMountTable;

/// Filesystem type rclone mounts show in the mount table.
const FS_TYPE: &str = "fuse.rclone";
/// A new mount must be live within this long.
const READY_LIMIT: Duration = Duration::from_secs(30);
/// How often the mount table is read while waiting.
const READY_POLL: Duration = Duration::from_millis(250);

/// Runs `rclone mount` processes for the cloud drives.
#[derive(Debug)]
pub struct RcloneMounter {
    volumes: PathBuf,
    configs: RcloneConfigDir,
    table: ProcMountTable,
    helper_dirs: Vec<PathBuf>,
    /// Parent of every supervisor's token: the server's shutdown token.
    shutdown: CancellationToken,
    // Plain mutex: held only to insert, remove or read a handle; never across an await.
    running: Mutex<HashMap<CloudDriveId, Supervisor>>,
}

impl RcloneMounter {
    /// `volumes` should be absolute. Mount processes stop when `shutdown` fires.
    pub fn new(
        volumes: PathBuf,
        configs: RcloneConfigDir,
        table: ProcMountTable,
        shutdown: CancellationToken,
    ) -> Self {
        Self {
            volumes,
            configs,
            table,
            helper_dirs: helpers::default_dirs(),
            shutdown,
            running: Mutex::default(),
        }
    }

    fn with_running<T>(&self, f: impl FnOnce(&mut HashMap<CloudDriveId, Supervisor>) -> T) -> T {
        // Holds whole handles only; a panic elsewhere cannot leave one half-written.
        f(&mut self.running.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Stops every mount process and waits for them (at server shutdown,
    /// after the shutdown token fired). Mounts are detached lazily.
    pub async fn stop_all(&self) {
        let all: Vec<Supervisor> = self.with_running(|m| m.drain().map(|(_, s)| s).collect());
        for supervisor in all {
            supervisor.stop().await;
        }
    }

    async fn is_mount_point(&self, dir: &Path) -> bool {
        self.table.is_mount_point(dir).await.unwrap_or(false)
    }

    async fn detach_lazily(&self, dir: &Path) {
        let _ = detach(&self.volumes, dir, true, DETACH_LIMIT).await;
    }

    /// An earlier folder is used again when it is directly under the volumes
    /// folder and, once a dead mount on it is detached, an empty plain folder.
    async fn reclaim(&self, dir: &Path) -> Option<PinnedDir> {
        if !helpers::directly_under(&self.volumes, dir) {
            return None;
        }
        if self.is_mount_point(dir).await {
            self.detach_lazily(dir).await;
            if self.is_mount_point(dir).await {
                return None;
            }
        }
        let pinned = PinnedDir::reopen(&self.volumes, dir).await?;
        pinned.is_empty().await.then_some(pinned)
    }

    async fn is_rclone_mount(&self, dir: &Path) -> bool {
        self.table.entries().await.is_ok_and(|entries| {
            entries
                .iter()
                .any(|e| e.mount_point == dir && e.fs_type == FS_TYPE)
        })
    }

    /// Waits until `dir` is an rclone mount. Fails as soon as the process
    /// ends (its message), or after [`READY_LIMIT`].
    async fn wait_ready(&self, supervisor: &mut Supervisor, dir: &Path) -> Result<(), DomainError> {
        let deadline = tokio::time::Instant::now() + READY_LIMIT;
        loop {
            if self.is_rclone_mount(dir).await {
                return Ok(());
            }
            match &*supervisor.state.borrow() {
                ProcessState::Restarting { last_error, .. } => {
                    return Err(DomainError::external("rclone mount", last_error));
                }
                ProcessState::Stopped => return Err(DomainError::external("rclone mount", "stopped")),
                ProcessState::Starting | ProcessState::Running => {}
            }
            if tokio::time::Instant::now() >= deadline {
                return Err(DomainError::external(
                    "rclone mount",
                    format!("not mounted after {}s", READY_LIMIT.as_secs()),
                ));
            }
            // Wakes on a state change or after a short poll of the mount table.
            tokio::select! {
                _ = supervisor.state.changed() => {}
                () = tokio::time::sleep(READY_POLL) => {}
            }
        }
    }
}

#[async_trait]
impl CloudMounter for RcloneMounter {
    async fn missing_helpers(&self) -> Vec<&'static str> {
        helpers::missing(&self.helper_dirs, &[RCLONE, FUSERMOUNT]).await
    }

    async fn live_mounts(&self) -> Result<Vec<PathBuf>, DomainError> {
        Ok(self
            .table
            .entries()
            .await?
            .into_iter()
            .filter(|e| e.fs_type == FS_TYPE)
            .map(|e| e.mount_point)
            .collect())
    }

    fn process_state(&self, id: CloudDriveId) -> ProcessState {
        self.with_running(|m| m.get(&id).map(|s| s.state.borrow().clone()))
            .unwrap_or_default()
    }

    async fn mount(&self, drive: &CloudDrive, reuse: Option<&Path>) -> Result<PathBuf, DomainError> {
        if let Some(package) = self.missing_helpers().await.first() {
            return Err(DomainError::Unavailable(package));
        }
        let config = self.configs.config_path(drive.id);
        if !tokio::fs::try_exists(&config).await.unwrap_or(false) {
            return Err(DomainError::Conflict("no account is connected".into()));
        }
        // A handle left from before (should not happen under the use-case lock): stop it.
        if let Some(old) = self.with_running(|m| m.remove(&drive.id)) {
            old.stop().await;
        }
        let reclaimed = match reuse {
            Some(dir) => self.reclaim(dir).await,
            None => None,
        };
        let pin = match reclaimed {
            Some(pin) => pin,
            None => PinnedDir::claim(&self.volumes, drive.spec.name.as_str()).await?,
        };
        let dir = pin.path().to_path_buf();
        let cache = self.configs.cache_path(drive.id);
        let prepared = match self.configs.ensure_dir().await {
            Ok(()) => tokio::fs::create_dir_all(&cache)
                .await
                .map_err(|e| DomainError::external("cloud drive cache", e))
                .and_then(|()| mount_args(&config, &cache, &pin.proc_path(), drive.spec.read_only)),
            Err(e) => Err(e),
        };
        let args = match prepared {
            Ok(args) => args,
            Err(e) => {
                pin.remove().await;
                return Err(e);
            }
        };
        let launcher = RcloneLauncher {
            id: drive.id,
            args,
            pin: std::sync::Arc::new(pin),
        };
        let mut supervisor = Supervisor::spawn(launcher, self.shutdown.child_token());
        match self.wait_ready(&mut supervisor, &dir).await {
            Ok(()) => {
                self.with_running(|m| m.insert(drive.id, supervisor));
                Ok(dir)
            }
            Err(e) => {
                // Not restarted: a process that never mounted would only fail again.
                supervisor.stop().await;
                remove_dir(&self.volumes, &dir).await;
                Err(e)
            }
        }
    }

    async fn unmount(&self, id: CloudDriveId, at: &Path, force: bool) -> Result<(), DomainError> {
        if !helpers::directly_under(&self.volumes, at) {
            return Err(DomainError::Forbidden);
        }
        let Some(supervisor) = self.with_running(|m| m.remove(&id)) else {
            // No process: only a dead mount can be left; detach it.
            if self.is_mount_point(at).await {
                self.detach_lazily(at).await;
            }
            remove_dir(&self.volumes, at).await;
            return Ok(());
        };
        // rclone exits once its mount is gone; tell the supervisor first so it does not restart it.
        supervisor.stop_requested.store(true, Ordering::SeqCst);
        let busy = match detach(&self.volumes, at, false, DETACH_LIMIT).await {
            Ok(Detach::Done) => false,
            // No answer in time: the same as busy.
            Ok(Detach::Busy | Detach::NoAnswer) => true,
            // Already gone (rclone exited): stop the process all the same.
            Err(DomainError::External { .. }) => false,
            Err(e) => {
                supervisor.stop_requested.store(false, Ordering::SeqCst);
                self.with_running(|m| m.insert(id, supervisor));
                return Err(e);
            }
        };
        if busy && !force {
            supervisor.stop_requested.store(false, Ordering::SeqCst);
            self.with_running(|m| m.insert(id, supervisor));
            return Err(DomainError::Conflict(
                "the drive is in use; force to detach it".into(),
            ));
        }
        // Detaches lazily what is left, waits for rclone (killing it after a grace period).
        supervisor.stop().await;
        // Only an empty folder goes; anything left in it stays for a person to look at.
        remove_dir(&self.volumes, at).await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use lar_domain::cloud_drives::{CloudConfigStore, CloudDriveSpec, CloudProvider, OAuthClient};

    use super::*;

    fn mounter(root: &Path, helper_dir: Option<&Path>) -> RcloneMounter {
        let mountinfo = root.join("mountinfo");
        std::fs::write(
            &mountinfo,
            format!(
                "22 1 179:2 / / rw - ext4 /dev/root rw\n\
                 50 22 0:60 / {}/Volumes/Old rw,nosuid,nodev - fuse.rclone lar: rw\n",
                root.display()
            ),
        )
        .unwrap();
        let mut m = RcloneMounter::new(
            root.join("Volumes"),
            RcloneConfigDir::new(root.join("cloud-drives")),
            ProcMountTable::new(mountinfo),
            CancellationToken::new(),
        );
        m.helper_dirs = helper_dir.map(Path::to_path_buf).into_iter().collect();
        m
    }

    fn drive() -> CloudDrive {
        CloudDrive {
            id: 1,
            spec: CloudDriveSpec::parse(
                "Drive",
                CloudProvider::GoogleDrive,
                Some(OAuthClient::parse("id", "secret").unwrap()),
                false,
                true,
            )
            .unwrap(),
            mount_point: None,
        }
    }

    #[tokio::test]
    async fn missing_helpers_are_unavailable_and_touch_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let m = mounter(tmp.path(), None);
        assert_eq!(m.missing_helpers().await, ["rclone", "fuse3"]);
        assert!(matches!(
            m.mount(&drive(), None).await,
            Err(DomainError::Unavailable("rclone"))
        ));
        assert!(!tmp.path().join("Volumes").exists());
    }

    #[tokio::test]
    async fn lists_only_rclone_mounts() {
        let tmp = tempfile::tempdir().unwrap();
        let m = mounter(tmp.path(), None);
        assert_eq!(m.live_mounts().await.unwrap(), [tmp.path().join("Volumes/Old")]);
        assert_eq!(m.process_state(1), ProcessState::Stopped);
    }

    #[tokio::test]
    async fn without_a_config_nothing_is_mounted() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        std::fs::write(bin.join("rclone"), "").unwrap();
        std::fs::write(bin.join("fusermount3"), "").unwrap();
        let m = mounter(tmp.path(), Some(&bin));
        assert!(matches!(
            m.mount(&drive(), None).await,
            Err(DomainError::Conflict(_))
        ));
        assert!(!tmp.path().join("Volumes/Drive").exists());
    }

    #[tokio::test]
    async fn a_mount_that_never_comes_up_fails_and_cleans_up() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        std::fs::write(bin.join("rclone"), "").unwrap();
        std::fs::write(bin.join("fusermount3"), "").unwrap();
        let m = mounter(tmp.path(), Some(&bin));
        m.configs.write(1, "[lar]\ntype = drive\n").await.unwrap();
        // The real rclone (if any) cannot mount here (not root, fake token); a
        // missing one fails to start. Either way: an error, no folder, no process.
        let e = m.mount(&drive(), None).await.unwrap_err();
        assert!(matches!(e, DomainError::External { .. }), "{e:?}");
        assert!(!tmp.path().join("Volumes/Drive").exists());
        assert_eq!(m.process_state(1), ProcessState::Stopped);
    }

    #[tokio::test]
    async fn reuses_only_empty_folders_of_ours() {
        let tmp = tempfile::tempdir().unwrap();
        let m = mounter(tmp.path(), None);
        let volumes = tmp.path().join("Volumes");
        std::fs::create_dir_all(volumes.join("Drive")).unwrap();
        assert!(m.reclaim(&volumes.join("Drive")).await.is_some());
        std::fs::write(volumes.join("Drive/file"), "x").unwrap();
        assert!(m.reclaim(&volumes.join("Drive")).await.is_none());
        std::os::unix::fs::symlink("/etc", volumes.join("Link")).unwrap();
        assert!(m.reclaim(&volumes.join("Link")).await.is_none());
        assert!(m.reclaim(Path::new("/")).await.is_none());
        // A dead mount that cannot be detached here (fake table) is not reused.
        assert!(m.reclaim(&volumes.join("Old")).await.is_none());
    }

    #[tokio::test]
    async fn unmount_refuses_paths_outside_volumes() {
        let tmp = tempfile::tempdir().unwrap();
        let m = mounter(tmp.path(), None);
        for p in [
            PathBuf::from("/"),
            tmp.path().join("Volumes"),
            tmp.path().join("Volumes/a/b"),
        ] {
            assert!(matches!(
                m.unmount(1, &p, true).await,
                Err(DomainError::Forbidden)
            ));
        }
        // Nothing running and nothing mounted: removes the empty folder.
        let dir = tmp.path().join("Volumes/Drive");
        std::fs::create_dir_all(&dir).unwrap();
        m.unmount(1, &dir, false).await.unwrap();
        assert!(!dir.exists());
    }
}
