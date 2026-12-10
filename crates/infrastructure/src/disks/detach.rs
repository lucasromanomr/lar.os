//! Detaches a mount directly under the volumes folder with `umount2` and
//! `UMOUNT_NOFOLLOW`, reached through the held `Volumes` descriptor: neither a
//! swapped `Volumes` nor a symlink put in place of the folder can make the
//! call detach some other mount of the machine (`umount(8)` follows both).

use std::os::fd::AsRawFd;
use std::path::Path;
use std::time::Duration;

use lar_domain::DomainError;
use rustix::io::Errno;
use rustix::mount::UnmountFlags;

use super::pinned_dir::{blocking, child_name, open_volumes};

/// How a detach ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Detach {
    Done,
    /// Something still uses the mount.
    Busy,
    /// The kernel did not answer in time (a network server that is gone).
    NoAnswer,
}

/// Detaches what is mounted on `dir`, which must sit directly inside
/// `volumes` (`Forbidden` otherwise). `lazy` detaches now and lets the kernel
/// clean up once nothing uses the mount.
pub(crate) async fn detach(
    volumes: &Path,
    dir: &Path,
    lazy: bool,
    limit: Duration,
) -> Result<Detach, DomainError> {
    let name = child_name(volumes, dir)?;
    let volumes = volumes.to_path_buf();
    let mut flags = UnmountFlags::NOFOLLOW;
    if lazy {
        flags |= UnmountFlags::DETACH;
    }
    // shortcut: a call stuck on a dead server keeps one blocking-pool thread
    // until the kernel gives up; `umount(8)` would hang the same way.
    let call = blocking(move || {
        let parent = open_volumes(&volumes, false)?;
        let target = Path::new("/proc/self/fd")
            .join(parent.as_raw_fd().to_string())
            .join(&name);
        Ok(rustix::mount::unmount(&target, flags))
    });
    match tokio::time::timeout(limit, call).await {
        Err(_) => Ok(Detach::NoAnswer),
        Ok(Err(e)) => Err(e),
        Ok(Ok(Ok(()))) => Ok(Detach::Done),
        Ok(Ok(Err(Errno::BUSY))) => Ok(Detach::Busy),
        Ok(Ok(Err(e))) => Err(DomainError::external("umount", e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const LIMIT: Duration = Duration::from_secs(5);

    #[tokio::test]
    async fn refuses_paths_outside_volumes() {
        let tmp = tempfile::tempdir().unwrap();
        let volumes = tmp.path().join("Volumes");
        for p in [
            tmp.path().to_path_buf(),
            volumes.clone(),
            volumes.join("a/b"),
            "/mnt/x".into(),
        ] {
            let e = detach(&volumes, &p, false, LIMIT).await.unwrap_err();
            assert!(matches!(e, DomainError::Forbidden), "{}", p.display());
        }
    }

    #[tokio::test]
    async fn refuses_a_symlinked_volumes_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let volumes = tmp.path().join("Volumes");
        std::os::unix::fs::symlink("/", &volumes).unwrap();
        let e = detach(&volumes, &volumes.join("proc"), true, LIMIT)
            .await
            .unwrap_err();
        assert!(matches!(e, DomainError::External { .. }), "{e:?}");
    }

    #[tokio::test]
    async fn never_follows_a_symlink_in_place_of_the_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let volumes = tmp.path().join("Volumes");
        std::fs::create_dir(&volumes).unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), volumes.join("Photos")).unwrap();
        // The link itself is not a mount point: refused without looking behind it.
        let e = detach(&volumes, &volumes.join("Photos"), true, LIMIT)
            .await
            .unwrap_err();
        assert!(matches!(e, DomainError::External { .. }), "{e:?}");
    }
}
