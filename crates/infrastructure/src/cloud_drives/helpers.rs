//! Finds the outside programs cloud drives need, without running them.

use std::path::{Path, PathBuf};

/// Where Debian, Raspberry Pi OS and the official rclone installer put programs.
pub(crate) const PROGRAM_DIRS: [&str; 6] = [
    "/usr/bin",
    "/usr/local/bin",
    "/bin",
    "/usr/sbin",
    "/sbin",
    "/snap/bin",
];

/// `(program, package that installs it)`.
pub(crate) const RCLONE: (&str, &str) = ("rclone", "rclone");
pub(crate) const FUSERMOUNT: (&str, &str) = ("fusermount3", "fuse3");

/// Whether `program` exists in one of `dirs`.
pub(crate) async fn installed(dirs: &[PathBuf], program: &str) -> bool {
    for dir in dirs {
        if tokio::fs::try_exists(dir.join(program)).await.unwrap_or(false) {
            return true;
        }
    }
    false
}

/// Packages of the programs that are missing from `dirs`.
pub(crate) async fn missing(dirs: &[PathBuf], programs: &[(&str, &'static str)]) -> Vec<&'static str> {
    let mut out = Vec::new();
    for (program, package) in programs {
        if !installed(dirs, program).await {
            out.push(*package);
        }
    }
    out
}

/// The default search list.
pub(crate) fn default_dirs() -> Vec<PathBuf> {
    PROGRAM_DIRS.iter().map(PathBuf::from).collect()
}

/// Whether `dir` sits directly inside `volumes`.
pub(crate) fn directly_under(volumes: &Path, dir: &Path) -> bool {
    dir.parent() == Some(volumes)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[tokio::test]
    async fn reports_missing_packages() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("rclone"), "").unwrap();
        let dirs = [tmp.path().to_path_buf()];
        assert!(installed(&dirs, "rclone").await);
        assert_eq!(missing(&dirs, &[RCLONE, FUSERMOUNT]).await, ["fuse3"]);
        assert!(directly_under(
            Path::new("/DATA/Volumes"),
            Path::new("/DATA/Volumes/Drive")
        ));
        assert!(!directly_under(
            Path::new("/DATA/Volumes"),
            Path::new("/DATA/Volumes/a/b")
        ));
    }
}
