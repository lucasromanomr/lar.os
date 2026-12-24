//! LarOS's own hidden folders on the disk an item lives on, so deleting or receiving a large
//! file there never copies it to the system disk.

use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// Holds the deleted items of a disk.
pub(crate) const TRASH: &str = ".lar-trash";
/// Holds the unfinished uploads of a disk.
pub(crate) const UPLOADS: &str = ".lar-uploads";
/// Free space left untouched on the system disk, so the server keeps room for its database and logs.
pub(super) const SYSTEM_RESERVE: u64 = 256 * 1024 * 1024;
/// `statfs` type of FUSE file systems (cloud drives, among others).
const FUSE: u64 = 0x6573_5546;

/// Whether `path` is one of these folders or sits inside one.
pub(super) fn is_private(path: &Path) -> bool {
    path.components()
        .any(|part| part.as_os_str() == TRASH || part.as_os_str() == UPLOADS)
}

/// The folder `name` at the top of the disk that holds `dir`, still below `root`, created when
/// missing and private to LarOS. `None` when `dir` shares the disk of `own` (the data folder),
/// which then does the job. Blocking.
pub(super) fn on_disk_of(root: &Path, dir: &Path, own: &Path, name: &str) -> io::Result<Option<PathBuf>> {
    let device = |path: &Path| std::fs::metadata(path).map(|meta| meta.dev());
    let disk = device(dir)?;
    if disk == device(own)? {
        return Ok(None);
    }
    let mut top = dir;
    while let Some(parent) = top.parent().filter(|parent| parent.starts_with(root)) {
        if device(parent)? != disk {
            break;
        }
        top = parent;
    }
    let folder = top.join(name);
    match std::fs::DirBuilder::new().mode(0o700).create(&folder) {
        Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
        _ => {}
    }
    // Never through a link someone else put there.
    if !std::fs::symlink_metadata(&folder)?.is_dir() {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    // Best effort: FAT and some network folders have no modes.
    let _ = std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700));
    Ok(Some(folder))
}

/// Whether `path` is on a FUSE file system: cloud drives cannot append to a file. Blocking.
pub(super) fn is_fuse(path: &Path) -> bool {
    rustix::fs::statfs(path).is_ok_and(|stat| u64::try_from(stat.f_type).is_ok_and(|kind| kind == FUSE))
}

/// `StorageFull` unless the disk of `dir` can take `bytes` and keep `reserve` free. A file system
/// that does not tell its size passes. Blocking.
pub(super) fn ensure_room(dir: &Path, bytes: u64, reserve: u64) -> io::Result<()> {
    let stat = rustix::fs::statvfs(dir)?;
    let free = stat.f_bavail.saturating_mul(stat.f_frsize);
    if stat.f_blocks > 0 && free < bytes.saturating_add(reserve) {
        return Err(io::ErrorKind::StorageFull.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_disk_gets_its_own_private_folder_at_its_top() {
        // /dev/shm is a file system of its own on every Linux machine that runs these tests.
        let disk = tempfile::tempdir_in("/dev/shm").unwrap();
        let system = tempfile::tempdir().unwrap();
        let photos = disk.path().join("photos/2026");
        std::fs::create_dir_all(&photos).unwrap();

        let folder = on_disk_of(disk.path(), &photos, system.path(), TRASH)
            .unwrap()
            .unwrap();
        assert_eq!(folder, disk.path().join(TRASH), "never above the root");
        let mode = std::fs::metadata(&folder).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        assert!(is_private(&folder.join("a/b")));
        assert!(!is_private(&photos));

        let same = on_disk_of(disk.path(), &photos, disk.path(), UPLOADS).unwrap();
        assert_eq!(same, None);
    }

    #[test]
    fn a_planted_link_is_refused() {
        let disk = tempfile::tempdir_in("/dev/shm").unwrap();
        let system = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(system.path(), disk.path().join(TRASH)).unwrap();
        assert!(on_disk_of(disk.path(), disk.path(), system.path(), TRASH).is_err());
    }

    #[test]
    fn a_disk_without_room_is_full() {
        let dir = tempfile::tempdir().unwrap();
        ensure_room(dir.path(), 1, 0).unwrap();
        let err = ensure_room(dir.path(), u64::MAX, SYSTEM_RESERVE).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::StorageFull);
    }
}
