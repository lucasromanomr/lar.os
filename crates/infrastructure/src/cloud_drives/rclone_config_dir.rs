//! The root-only folder with one rclone config file per drive
//! (`<LAR_DATA_DIR>/cloud-drives/<id>.conf`, holding the OAuth token) and
//! the drives' VFS caches (`cache/<id>/`).

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::cloud_drives::{CloudConfigStore, CloudDriveId};
use tokio::io::AsyncWriteExt;

fn io(e: std::io::Error) -> DomainError {
    DomainError::external("cloud drive config", e)
}

/// [`CloudConfigStore`] in a directory set to `0700`.
#[derive(Debug, Clone)]
pub struct RcloneConfigDir {
    dir: PathBuf,
}

impl RcloneConfigDir {
    /// `dir` is created on first use.
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// The config file of `id`.
    pub(crate) fn config_path(&self, id: CloudDriveId) -> PathBuf {
        self.dir.join(format!("{id}.conf"))
    }

    /// The VFS cache folder of `id`.
    pub(crate) fn cache_path(&self, id: CloudDriveId) -> PathBuf {
        self.dir.join("cache").join(id.to_string())
    }

    /// A config path that never exists, for `rclone authorize` (which needs
    /// none) so it never reads or writes root's own rclone config.
    pub(crate) fn unused_config_path(&self) -> PathBuf {
        self.dir.join("authorize-unused.conf")
    }

    /// Creates the directory as 0700, refusing a symlink in its place.
    pub(crate) async fn ensure_dir(&self) -> Result<(), DomainError> {
        tokio::fs::create_dir_all(&self.dir).await.map_err(io)?;
        let meta = tokio::fs::symlink_metadata(&self.dir).await.map_err(io)?;
        if !meta.is_dir() {
            return Err(DomainError::external(
                "cloud drive config",
                "the directory is not a plain directory",
            ));
        }
        tokio::fs::set_permissions(&self.dir, std::fs::Permissions::from_mode(0o700))
            .await
            .map_err(io)
    }
}

async fn remove_file_if_there(path: &Path) -> Result<(), DomainError> {
    match tokio::fs::remove_file(path).await {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(e)),
        _ => Ok(()),
    }
}

#[async_trait]
impl CloudConfigStore for RcloneConfigDir {
    async fn exists(&self, id: CloudDriveId) -> Result<bool, DomainError> {
        tokio::fs::try_exists(self.config_path(id)).await.map_err(io)
    }

    /// Atomic: a fresh `0600` temporary file (a stale one is deleted first,
    /// never reused, so its mode is ours) renamed over the config.
    async fn write(&self, id: CloudDriveId, text: &str) -> Result<(), DomainError> {
        self.ensure_dir().await?;
        let tmp = self.dir.join(format!("{id}.conf.tmp"));
        remove_file_if_there(&tmp).await?;
        let mut file = tokio::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)
            .await
            .map_err(io)?;
        file.write_all(text.as_bytes()).await.map_err(io)?;
        file.sync_all().await.map_err(io)?;
        drop(file);
        tokio::fs::rename(&tmp, self.config_path(id)).await.map_err(io)
    }

    async fn remove(&self, id: CloudDriveId) -> Result<(), DomainError> {
        remove_file_if_there(&self.config_path(id)).await?;
        match tokio::fs::remove_dir_all(self.cache_path(id)).await {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(e)),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[tokio::test]
    async fn writes_privately_and_removes_with_the_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = RcloneConfigDir::new(tmp.path().join("cloud-drives"));
        assert!(!dir.exists(4).await.unwrap());
        dir.write(4, "[lar]\n").await.unwrap();
        dir.write(4, "[lar]\ntype = drive\n").await.unwrap();
        let path = dir.config_path(4);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[lar]\ntype = drive\n");
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let dir_mode = std::fs::metadata(tmp.path().join("cloud-drives"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(dir_mode & 0o777, 0o700);
        std::fs::create_dir_all(dir.cache_path(4).join("vfs")).unwrap();
        dir.remove(4).await.unwrap();
        assert!(!dir.exists(4).await.unwrap());
        assert!(!dir.cache_path(4).exists());
        dir.remove(4).await.unwrap();
    }

    #[tokio::test]
    async fn refuses_a_symlinked_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let link = tmp.path().join("cloud-drives");
        std::os::unix::fs::symlink(tmp.path(), &link).unwrap();
        assert!(RcloneConfigDir::new(link).write(1, "x").await.is_err());
    }
}
