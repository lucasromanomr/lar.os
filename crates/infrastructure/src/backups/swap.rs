//! Puts a restored copy of a folder in place of the current one, keeping the
//! current one beside it, so an in-place restore can itself be undone.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

/// `<parent>/.lar-restore-<stamp>`: where restic writes before the swap. A
/// sibling, so the final rename stays on one filesystem.
pub(super) fn staging_for(path: &Path, stamp: &str) -> Option<PathBuf> {
    Some(path.parent()?.join(format!(".lar-restore-{stamp}")))
}

/// Where restic put `path` below `staging` (it keeps the absolute path).
pub(super) fn restored_in(staging: &Path, path: &Path) -> PathBuf {
    staging.join(path.strip_prefix("/").unwrap_or(path))
}

/// `<path>.before-restore-<stamp>`.
pub(super) fn kept_aside(path: &Path, stamp: &str) -> Option<PathBuf> {
    let mut name = OsString::from(path.file_name()?);
    name.push(format!(".before-restore-{stamp}"));
    Some(path.with_file_name(name))
}

/// Moves `path` aside (when it exists) and `restored` into its place, then
/// removes what is left of the staging folder.
pub(super) async fn swap_in(path: &Path, restored: &Path, staging: &Path, stamp: &str) -> io::Result<()> {
    if tokio::fs::symlink_metadata(restored).await.is_err() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "the copy does not hold this folder",
        ));
    }
    let aside = kept_aside(path, stamp).ok_or_else(|| io::Error::other("no folder name"))?;
    let had_current = tokio::fs::symlink_metadata(path).await.is_ok();
    if had_current {
        tokio::fs::rename(path, &aside).await?;
    }
    if let Err(e) = tokio::fs::rename(restored, path).await {
        if had_current {
            // Put the current data back rather than leave nothing in place.
            let _ = tokio::fs::rename(&aside, path).await;
        }
        return Err(e);
    }
    let _ = tokio::fs::remove_dir_all(staging).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        let p = Path::new("/DATA/AppData/a");
        assert_eq!(
            staging_for(p, "S").unwrap(),
            Path::new("/DATA/AppData/.lar-restore-S")
        );
        assert_eq!(
            restored_in(Path::new("/DATA/AppData/.lar-restore-S"), p),
            Path::new("/DATA/AppData/.lar-restore-S/DATA/AppData/a")
        );
        assert_eq!(
            kept_aside(p, "S").unwrap(),
            Path::new("/DATA/AppData/a.before-restore-S")
        );
    }

    #[tokio::test]
    async fn keeps_the_current_folder_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app");
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("new.txt"), "now").unwrap();
        let staging = staging_for(&path, "S").unwrap();
        let restored = restored_in(&staging, &path);
        std::fs::create_dir_all(&restored).unwrap();
        std::fs::write(restored.join("old.txt"), "then").unwrap();

        swap_in(&path, &restored, &staging, "S").await.unwrap();
        assert_eq!(std::fs::read_to_string(path.join("old.txt")).unwrap(), "then");
        assert!(!path.join("new.txt").exists());
        assert!(dir.path().join("app.before-restore-S/new.txt").exists());
        assert!(!staging.exists());
    }

    #[tokio::test]
    async fn a_missing_copy_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("app");
        std::fs::create_dir(&path).unwrap();
        let staging = staging_for(&path, "S").unwrap();
        assert!(
            swap_in(&path, &restored_in(&staging, &path), &staging, "S")
                .await
                .is_err()
        );
        assert!(path.exists());
    }
}
