//! Moves that never overwrite: a rename when both ends share a filesystem,
//! otherwise a private copy that is published under its final name at the end.

use std::io;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

use rustix::fs::{CWD, RenameFlags, renameat_with};
use rustix::io::Errno;

use super::disk_folder::ensure_room;
use super::jail::{remove_any, tree_size};
use crate::staging::StagingDir;

/// Why [`move_path`] failed, and so what the source looks like now.
#[derive(Debug)]
pub(super) enum MoveError {
    /// Nothing changed: the source is intact and the destination was not created.
    NotMoved(io::Error),
    /// The copy is complete at the destination, but removing the source failed,
    /// possibly halfway through a folder.
    SourceLeft(io::Error),
}

impl MoveError {
    /// The underlying error, whatever stage it came from.
    pub(super) fn into_io(self) -> io::Error {
        match self {
            Self::NotMoved(e) | Self::SourceLeft(e) => e,
        }
    }
}

/// Moves `from` to `to`, failing with `AlreadyExists` when `to` is taken.
/// Renames, or copies then deletes when the two are on different filesystems
/// (the files root and the trash may live on different disks).
pub(super) async fn move_path(from: &Path, to: &Path) -> Result<(), MoveError> {
    let (from, to) = (from.to_owned(), to.to_owned());
    tokio::task::spawn_blocking(move || match rename_noreplace(&from, &to) {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => copy_then_remove(&from, &to),
        other => other.map_err(MoveError::NotMoved),
    })
    .await
    .map_err(|e| MoveError::NotMoved(io::Error::other(e)))?
}

/// `rename` that refuses to replace an existing `to`, even one that appears
/// after the caller checked, where the filesystem can promise that.
///
/// Cloud drives, FAT and some network folders do not know the flag. There the check and the
/// rename are two steps, and an item created in that instant is replaced; without this nothing
/// could be moved or uploaded to them.
pub(crate) fn rename_noreplace(from: &Path, to: &Path) -> io::Result<()> {
    match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
        Err(Errno::INVAL | Errno::NOSYS | Errno::OPNOTSUPP) => {
            match std::fs::symlink_metadata(to) {
                Ok(_) => return Err(io::ErrorKind::AlreadyExists.into()),
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                Err(_) => {}
            }
            // An invalid move (a folder into itself) fails here too.
            std::fs::rename(from, to)
        }
        other => other.map_err(Into::into),
    }
}

fn copy_then_remove(from: &Path, to: &Path) -> Result<(), MoveError> {
    let parent = to.parent().unwrap_or(Path::new("/"));
    tree_size(from)
        .and_then(|bytes| ensure_room(parent, bytes, 0))
        .map_err(MoveError::NotMoved)?;
    // The copy grows inside a private folder (mode 0700) next to `to`; only this
    // operation ever writes there, and dropping it removes nothing else.
    let staging = StagingDir::create(".lar-move-", parent).map_err(MoveError::NotMoved)?;
    let copy: PathBuf = staging.path().join("item");
    copy_tree(from, &copy).map_err(MoveError::NotMoved)?;
    rename_noreplace(&copy, to).map_err(MoveError::NotMoved)?;
    drop(staging);
    remove_any(from).map_err(MoveError::SourceLeft)
}

/// Copies files, folders and symlinks (as links, never followed). Folders are
/// created private and get the source's mode only once their content is in.
pub(super) fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    let meta = std::fs::symlink_metadata(from)?;
    let file_type = meta.file_type();
    if file_type.is_symlink() {
        std::os::unix::fs::symlink(std::fs::read_link(from)?, to)
    } else if file_type.is_dir() {
        std::fs::DirBuilder::new().mode(0o700).create(to)?;
        for child in std::fs::read_dir(from)? {
            let child = child?;
            copy_tree(&child.path(), &to.join(child.file_name()))?;
        }
        std::fs::set_permissions(to, std::fs::Permissions::from_mode(meta.permissions().mode()))
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn copy_then_remove_keeps_links_and_modes() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        fs::create_dir_all(src.join("sub")).unwrap();
        fs::write(src.join("sub/a.txt"), "abc").unwrap();
        fs::set_permissions(src.join("sub"), fs::Permissions::from_mode(0o700)).unwrap();
        fs::set_permissions(&src, fs::Permissions::from_mode(0o750)).unwrap();
        std::os::unix::fs::symlink("/etc/passwd", src.join("link")).unwrap();

        copy_then_remove(&src, &tmp.path().join("dst")).unwrap();

        let dst = tmp.path().join("dst");
        assert!(!src.exists());
        assert_eq!(fs::read_to_string(dst.join("sub/a.txt")).unwrap(), "abc");
        assert_eq!(fs::read_link(dst.join("link")).unwrap(), Path::new("/etc/passwd"));
        assert_eq!(tree_size(&dst).unwrap(), 3 + "/etc/passwd".len() as u64);
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&dst.join("sub")), 0o700);
        assert_eq!(mode(&dst), 0o750);
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1, "no staging left");
    }

    #[test]
    fn failed_copy_leaves_source_and_no_half_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        fs::create_dir(&src).unwrap();
        fs::write(src.join("a"), "x").unwrap();
        let dst = tmp.path().join("missing-parent/dst");

        assert!(matches!(
            copy_then_remove(&src, &dst),
            Err(MoveError::NotMoved(_))
        ));
        assert!(src.join("a").exists());
        assert!(!dst.exists());
    }

    #[test]
    fn an_existing_destination_is_never_replaced_or_deleted() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        fs::create_dir(&src).unwrap();
        fs::write(src.join("a"), "mine").unwrap();
        let dst = tmp.path().join("dst");
        fs::create_dir(&dst).unwrap();
        fs::write(dst.join("b"), "theirs").unwrap();

        let err = copy_then_remove(&src, &dst).unwrap_err().into_io();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(dst.join("b")).unwrap(), "theirs");
        assert!(src.join("a").exists());
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 2, "no staging left");
    }

    #[test]
    fn a_folder_never_moves_into_itself() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("dir");
        fs::create_dir(&dir).unwrap();
        // The same EINVAL a filesystem without no-replace renames answers.
        assert!(rename_noreplace(&dir, &dir.join("inside")).is_err());
        assert!(dir.is_dir());
        assert!(!dir.join("inside").exists());
    }

    #[tokio::test]
    async fn rename_refuses_to_overwrite() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("a"), "a").unwrap();
        fs::write(tmp.path().join("b"), "b").unwrap();
        let err = move_path(&tmp.path().join("a"), &tmp.path().join("b"))
            .await
            .unwrap_err();
        assert_eq!(err.into_io().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(tmp.path().join("b")).unwrap(), "b");
    }
}
