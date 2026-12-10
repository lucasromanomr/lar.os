use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::remote_mounts::{
    NetworkMounter, Protocol, RemoteMount, ShareKind, mount_options, mount_source,
};

use super::{CredentialsDir, ProcMountTable};
use crate::disks::command::run_pinned;
use crate::disks::detach::{Detach, detach};
use crate::disks::pinned_dir::{CHILD_TARGET, PinnedDir, remove_dir};

/// `mount` gets this long to reach the server; past it the attempt fails.
const MOUNT_LIMIT: Duration = Duration::from_secs(30);
/// `umount` of a dead server can hang; past this it counts as busy.
const UNMOUNT_LIMIT: Duration = Duration::from_secs(15);
/// Where Debian, Raspberry Pi OS and most distributions install mount helpers.
const HELPER_DIRS: [&str; 4] = ["/usr/sbin", "/sbin", "/usr/bin", "/bin"];
/// Longest tool message kept for the status.
const MAX_MESSAGE: usize = 300;

/// Mounts CIFS and NFS shares with `mount` (and detaches them with `umount2`)
/// under the volumes directory shared with USB disks (`<files root>/Volumes`),
/// holding the folder by descriptor in between (see
/// [`crate::disks::pinned_dir`]).
#[derive(Debug)]
pub struct SystemNetworkMounter {
    volumes: PathBuf,
    credentials: CredentialsDir,
    table: ProcMountTable,
    helper_dirs: Vec<PathBuf>,
}

impl SystemNetworkMounter {
    /// `volumes` should be absolute; `credentials` holds the transient SMB login files.
    pub fn new(volumes: PathBuf, credentials: CredentialsDir, table: ProcMountTable) -> Self {
        Self {
            volumes,
            credentials,
            table,
            helper_dirs: HELPER_DIRS.iter().map(PathBuf::from).collect(),
        }
    }

    fn owns(&self, dir: &Path) -> bool {
        dir.parent() == Some(self.volumes.as_path())
    }

    /// An earlier folder of ours is used again only if it is still an empty
    /// plain directory directly under the volumes directory (itself a plain
    /// directory, not a link leading elsewhere), with nothing mounted on it.
    /// Anything else gets a fresh folder.
    async fn reusable(&self, dir: &Path) -> Option<PinnedDir> {
        if self.table.is_mount_point(dir).await.unwrap_or(true) {
            return None;
        }
        let pinned = PinnedDir::reopen(&self.volumes, dir).await?;
        pinned.is_empty().await.then_some(pinned)
    }

    async fn run_mount(&self, mount: &RemoteMount, dir: &PinnedDir) -> Result<(), DomainError> {
        let spec = &mount.spec;
        let credentials = match &spec.protocol {
            Protocol::Smb {
                login: Some(login), ..
            } => Some(self.credentials.write(mount.id, login).await?),
            _ => None,
        };
        let result = async {
            let options = mount_options(spec, credentials.as_deref())?;
            let source = mount_source(spec);
            // The folder is the descriptor the child inherits; `--no-canonicalize`
            // keeps `mount` from turning it back into a path.
            let args: [&std::ffi::OsStr; 7] = [
                "--no-canonicalize".as_ref(),
                "-t".as_ref(),
                spec.kind().fs_type().as_ref(),
                "-o".as_ref(),
                options.as_ref(),
                source.as_ref(),
                CHILD_TARGET.as_ref(),
            ];
            let out = run_pinned("mount", args, MOUNT_LIMIT, dir.fd()).await?;
            if out.code == Some(0) {
                Ok(())
            } else {
                Err(DomainError::external("mount", short(&out.stderr)))
            }
        }
        .await;
        // The kernel keeps the login once mounted; the file is only needed during `mount`.
        if credentials.is_some()
            && let Err(e) = self.credentials.remove(mount.id).await
        {
            tracing::warn!(error = %e, "could not remove a credentials file");
        }
        result
    }

    /// Undoes a failed attempt: a mount the kernel finished after `mount`
    /// was killed is detached, then the (empty) folder goes.
    async fn clean_up(&self, dir: PinnedDir) {
        if self.table.is_mount_point(dir.path()).await.unwrap_or(false) {
            let _ = detach(&self.volumes, dir.path(), true, UNMOUNT_LIMIT).await;
        }
        dir.remove().await;
    }
}

/// First line of a tool message, capped, for the status shown to the user.
fn short(message: &str) -> String {
    let line = message.lines().find(|l| !l.trim().is_empty()).unwrap_or("failed");
    line.chars().take(MAX_MESSAGE).collect()
}

#[async_trait]
impl NetworkMounter for SystemNetworkMounter {
    async fn helper_installed(&self, kind: ShareKind) -> bool {
        for dir in &self.helper_dirs {
            if tokio::fs::try_exists(dir.join(kind.helper()))
                .await
                .unwrap_or(false)
            {
                return true;
            }
        }
        false
    }

    async fn mount(&self, mount: &RemoteMount, reuse: Option<&Path>) -> Result<PathBuf, DomainError> {
        let kind = mount.spec.kind();
        if !self.helper_installed(kind).await {
            return Err(DomainError::Unavailable(kind.helper()));
        }
        let reused = match reuse {
            Some(dir) => self.reusable(dir).await,
            None => None,
        };
        let dir = match reused {
            Some(dir) => dir,
            None => PinnedDir::claim(&self.volumes, mount.spec.name.as_str()).await?,
        };
        match self.run_mount(mount, &dir).await {
            Ok(()) => Ok(dir.path().to_path_buf()),
            Err(e) => {
                self.clean_up(dir).await;
                Err(e)
            }
        }
    }

    async fn unmount(&self, at: &Path, force: bool) -> Result<(), DomainError> {
        if !self.owns(at) {
            return Err(DomainError::Forbidden);
        }
        let stuck = match detach(&self.volumes, at, false, UNMOUNT_LIMIT).await? {
            Detach::Done => false,
            // No answer in time: a dead server; same treatment as busy.
            Detach::Busy | Detach::NoAnswer => true,
        };
        if stuck {
            if !force {
                return Err(DomainError::Conflict(
                    "the share is in use or its server does not answer; force to detach it".into(),
                ));
            }
            // Lazy: detached now, cleaned up by the kernel once nothing uses it.
            if detach(&self.volumes, at, true, UNMOUNT_LIMIT).await? != Detach::Done {
                return Err(DomainError::external("umount", "the share could not be detached"));
            }
        }
        // Only an empty directory goes; anything left in it stays for a person to look at.
        remove_dir(&self.volumes, at).await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::remote_mounts::{RemoteMountInput, RemoteMountSpec, Secret};

    use super::*;

    fn mounter(root: &Path, helper_dir: Option<&Path>) -> SystemNetworkMounter {
        let mountinfo = root.join("mountinfo");
        std::fs::write(&mountinfo, "22 1 179:2 / / rw - ext4 /dev/root rw\n").unwrap();
        let mut m = SystemNetworkMounter::new(
            root.join("Volumes"),
            CredentialsDir::new(root.join("creds")),
            ProcMountTable::new(mountinfo),
        );
        m.helper_dirs = helper_dir.map(Path::to_path_buf).into_iter().collect();
        m
    }

    fn smb_mount() -> RemoteMount {
        RemoteMount {
            id: 3,
            spec: RemoteMountSpec::parse(RemoteMountInput {
                name: "NAS".into(),
                kind: ShareKind::Smb,
                // Reserved for documentation: never answers.
                host: "192.0.2.1".into(),
                share: "Photos".into(),
                username: Some("lucas".into()),
                password: Some(Secret::parse("pw").unwrap()),
                version: None,
                read_only: true,
                auto_mount: false,
            })
            .unwrap(),
            mount_point: None,
        }
    }

    #[tokio::test]
    async fn probes_helpers() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join("sbin");
        std::fs::create_dir(&bin).unwrap();
        std::fs::write(bin.join("mount.cifs"), "").unwrap();
        let m = mounter(tmp.path(), Some(&bin));
        assert!(m.helper_installed(ShareKind::Smb).await);
        assert!(!m.helper_installed(ShareKind::Nfs).await);
    }

    #[tokio::test]
    async fn missing_helper_is_unavailable_and_touches_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let m = mounter(tmp.path(), None);
        let e = m.mount(&smb_mount(), None).await.unwrap_err();
        assert!(matches!(e, DomainError::Unavailable("mount.cifs")));
        assert!(!tmp.path().join("Volumes").exists());
    }

    #[tokio::test]
    async fn failed_mount_leaves_no_folder_and_no_credentials() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join("sbin");
        std::fs::create_dir(&bin).unwrap();
        std::fs::write(bin.join("mount.cifs"), "").unwrap();
        let m = mounter(tmp.path(), Some(&bin));
        // Not root in tests (or no such server): `mount` fails either way.
        assert!(m.mount(&smb_mount(), None).await.is_err());
        assert!(!tmp.path().join("Volumes/NAS").exists());
        assert!(!tmp.path().join("creds/3.credentials").exists());
    }

    #[tokio::test]
    async fn reuses_only_an_empty_plain_folder_of_ours() {
        let tmp = tempfile::tempdir().unwrap();
        let m = mounter(tmp.path(), None);
        let volumes = tmp.path().join("Volumes");
        std::fs::create_dir_all(volumes.join("NAS")).unwrap();
        assert!(m.reusable(&volumes.join("NAS")).await.is_some());
        std::fs::write(volumes.join("NAS/file"), "x").unwrap();
        assert!(m.reusable(&volumes.join("NAS")).await.is_none());
        std::os::unix::fs::symlink("/etc", volumes.join("Link")).unwrap();
        assert!(m.reusable(&volumes.join("Link")).await.is_none());
        std::fs::create_dir_all(tmp.path().join("elsewhere")).unwrap();
        assert!(m.reusable(&tmp.path().join("elsewhere")).await.is_none());
        assert!(m.reusable(Path::new("/")).await.is_none());
    }

    #[tokio::test]
    async fn does_not_reuse_through_a_symlinked_volumes_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let m = mounter(tmp.path(), None);
        let outside = tmp.path().join("outside");
        std::fs::create_dir_all(outside.join("NAS")).unwrap();
        std::os::unix::fs::symlink(&outside, tmp.path().join("Volumes")).unwrap();
        assert!(m.reusable(&tmp.path().join("Volumes/NAS")).await.is_none());
    }

    #[tokio::test]
    async fn unmount_refuses_paths_outside_volumes() {
        let tmp = tempfile::tempdir().unwrap();
        let m = mounter(tmp.path(), None);
        let volumes = tmp.path().join("Volumes");
        for p in [
            PathBuf::from("/"),
            volumes.clone(),
            volumes.join("a/b"),
            "/mnt/nas".into(),
        ] {
            assert!(
                matches!(m.unmount(&p, true).await, Err(DomainError::Forbidden)),
                "{}",
                p.display()
            );
        }
    }

    #[test]
    fn keeps_the_first_line_of_tool_messages() {
        assert_eq!(
            short("\nmount error(13): Permission denied\nRefer to the mount.cifs(8) manual page"),
            "mount error(13): Permission denied"
        );
        assert_eq!(short(&"x".repeat(1000)).len(), MAX_MESSAGE);
    }
}
