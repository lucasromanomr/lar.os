//! Creates and re-owns bind-mount folders inside one app's data folder, for
//! [`super::LocalAppFiles`]. Blocking: callers run it in `spawn_blocking`.
//!
//! Every step works on the link itself (`symlink_metadata`, `lchown`), so a
//! link planted inside the data folder can never lead a change outside it.

use std::io::{Error, ErrorKind};
use std::os::unix::fs::{MetadataExt, lchown};
use std::path::{Path, PathBuf};

use lar_domain::apps::{DataFolder, FolderOwner, OwnershipReport};

/// Applies `folders` below `data` (`<files_root>/AppData/<id>`, whose parent is
/// `AppData`). With `repair`, entries owned by `from` (root in production) are
/// handed to each folder's owner, recursively.
pub(super) fn own_folders(
    data: &Path,
    folders: &[DataFolder],
    repair: bool,
    from: (u32, u32),
) -> std::io::Result<OwnershipReport> {
    let mut report = OwnershipReport::default();
    if folders.is_empty() {
        return Ok(report);
    }
    // `AppData` may be missing on a new server, but never a link.
    if let Some(app_data) = data.parent().filter(|p| std::fs::symlink_metadata(p).is_ok()) {
        refuse_link(app_data)?;
    }
    std::fs::create_dir_all(data)?;
    refuse_link(data)?;
    for folder in folders {
        let Some(path) = prepare(data, folder, &mut report)? else {
            continue;
        };
        if repair {
            report.fixed += repair_tree(&path, folder.owner, from)?;
        }
    }
    Ok(report)
}

/// Fails when `path` is a link or not a folder: nothing below it is safe to touch.
fn refuse_link(path: &Path) -> std::io::Result<()> {
    let meta = std::fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(Error::new(
            ErrorKind::PermissionDenied,
            format!("{} is not a plain folder", path.display()),
        ));
    }
    Ok(())
}

/// Walks to `folder` one segment at a time, creating what is missing (owned by
/// the folder's owner). `None` when a segment is a link, a file or a name
/// that could leave the folder: that mount is left alone.
fn prepare(
    data: &Path,
    folder: &DataFolder,
    report: &mut OwnershipReport,
) -> std::io::Result<Option<PathBuf>> {
    let mut path = data.to_path_buf();
    for segment in folder.folder.split('/').filter(|s| !s.is_empty()) {
        if segment == "." || segment == ".." {
            return Ok(None);
        }
        path.push(segment);
        match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() || !meta.is_dir() => {
                tracing::info!(path = %path.display(), "skipping a bind mount that is a link or a file");
                return Ok(None);
            }
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => {
                std::fs::create_dir(&path)?;
                lchown(&path, Some(folder.owner.uid), Some(folder.owner.gid))?;
                report.created += 1;
            }
            Err(e) => return Err(e),
        }
    }
    Ok(Some(path))
}

/// Hands every entry at or below `top` owned by `from` to `owner`; links are
/// neither changed nor followed. Returns how many entries changed.
fn repair_tree(top: &Path, owner: FolderOwner, from: (u32, u32)) -> std::io::Result<u32> {
    let mut fixed = 0;
    let mut pending = vec![top.to_path_buf()];
    while let Some(path) = pending.pop() {
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            // Removed while we walk (the app may be running): nothing to fix.
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if (meta.uid(), meta.gid()) == from {
            lchown(&path, Some(owner.uid), Some(owner.gid))?;
            fixed += 1;
        }
        if meta.is_dir() {
            for entry in std::fs::read_dir(&path)? {
                pending.push(entry?.path());
            }
        }
    }
    Ok(fixed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn me() -> FolderOwner {
        // A fresh folder belongs to whoever runs the tests.
        let mine = std::fs::metadata(tempfile::tempdir().unwrap().path()).unwrap();
        FolderOwner {
            uid: mine.uid(),
            gid: mine.gid(),
        }
    }

    fn folder(path: &str) -> DataFolder {
        DataFolder {
            folder: path.into(),
            owner: me(),
        }
    }

    fn setup() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("AppData/web");
        (dir, data)
    }

    #[test]
    fn creates_missing_folders_owned_by_the_app_user() {
        let (_dir, data) = setup();
        let report = own_folders(
            &data,
            &[folder("data"), folder("conf/x"), folder("")],
            false,
            (0, 0),
        )
        .unwrap();
        assert_eq!(report, OwnershipReport { created: 3, fixed: 0 });
        assert!(data.join("data").is_dir() && data.join("conf/x").is_dir());
        let again = own_folders(&data, &[folder("data")], false, (0, 0)).unwrap();
        assert_eq!(again, OwnershipReport::default());
    }

    #[test]
    fn skips_links_files_and_escapes() {
        let (dir, data) = setup();
        let outside = dir.path().join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        std::os::unix::fs::symlink(&outside, data.join("link")).unwrap();
        std::fs::write(data.join("file"), "x").unwrap();
        let me = (me().uid, me().gid);
        let folders = [
            folder("link/inner"),
            folder("link"),
            folder("file"),
            folder("../outside"),
        ];
        let report = own_folders(&data, &folders, true, me).unwrap();
        assert_eq!(report, OwnershipReport::default());
        assert!(!outside.join("inner").exists());
        assert!(!dir.path().join("AppData/outside").exists());
    }

    #[test]
    fn refuses_a_linked_data_folder() {
        let (dir, data) = setup();
        std::fs::create_dir_all(dir.path().join("elsewhere")).unwrap();
        std::fs::create_dir_all(dir.path().join("AppData")).unwrap();
        std::os::unix::fs::symlink(dir.path().join("elsewhere"), &data).unwrap();
        assert!(own_folders(&data, &[folder("x")], false, (0, 0)).is_err());
        assert!(!dir.path().join("elsewhere/x").exists());
    }

    #[test]
    fn existing_entries_are_re_owned_only_when_repairing() {
        let (dir, data) = setup();
        std::fs::create_dir_all(data.join("data/sub")).unwrap();
        std::fs::write(data.join("data/sub/db"), "x").unwrap();
        std::os::unix::fs::symlink(dir.path(), data.join("data/up")).unwrap();
        // Unprivileged tests cannot make root-owned files, so "root" here is
        // the test user: the walk hands it the same owner it already has.
        let from = (me().uid, me().gid);
        let plain = own_folders(&data, &[folder("data")], false, from).unwrap();
        assert_eq!(plain.fixed, 0);
        let repaired = own_folders(&data, &[folder("data")], true, from).unwrap();
        assert_eq!(
            repaired.fixed, 3,
            "data, data/sub and data/sub/db; the link is skipped"
        );
        let other = own_folders(&data, &[folder("data")], true, (u32::MAX - 1, 0)).unwrap();
        assert_eq!(other.fixed, 0, "entries owned by someone else stay theirs");
    }

    #[test]
    fn hands_folders_to_another_user_when_running_as_root() {
        if me().uid != 0 {
            return; // only root may give files away; the e2e test covers the Pi.
        }
        let (_dir, data) = setup();
        let openlist = FolderOwner { uid: 1001, gid: 1001 };
        std::fs::create_dir_all(data.join("old/sub")).unwrap();
        let folders = |f: &str| {
            [DataFolder {
                folder: f.into(),
                owner: openlist,
            }]
        };
        own_folders(&data, &folders("new"), false, (0, 0)).unwrap();
        own_folders(&data, &folders("old"), false, (0, 0)).unwrap();
        let uid = |p: &str| std::fs::symlink_metadata(data.join(p)).unwrap().uid();
        assert_eq!((uid("new"), uid("old"), uid("old/sub")), (1001, 0, 0));
        let report = own_folders(&data, &folders("old"), true, (0, 0)).unwrap();
        assert_eq!(report.fixed, 2);
        assert_eq!((uid("old"), uid("old/sub")), (1001, 1001));
    }
}
