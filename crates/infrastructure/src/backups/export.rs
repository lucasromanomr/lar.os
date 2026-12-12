//! Make a single-snapshot restic repository in private storage and archive it without decrypting files.

use std::{
    io::Seek,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};

use async_trait::async_trait;
use lar_domain::{
    DomainError,
    backups::{BackupRepo, ExportFile, SnapshotExporter, SnapshotId},
    cloud_drives::{CloudConfigStore, CloudDriveId, CloudDriveRepository, CloudProvider, RCLONE_REMOTE},
    files::ByteStream,
};
use tempfile::NamedTempFile;
use tokio_util::io::ReaderStream;

use super::ResticEngine;
use crate::cloud_drives::{RcloneConfigDir, SqliteCloudDriveRepository};

/// Uses the same repositories, private restic cache and connected drives as the server.
#[derive(Debug)]
pub struct PortableSnapshots {
    pub(super) engine: Arc<ResticEngine>,
    configs: RcloneConfigDir,
    drives: SqliteCloudDriveRepository,
}

impl PortableSnapshots {
    /// No second account or OAuth configuration is needed for uploads.
    pub fn new(
        engine: Arc<ResticEngine>,
        configs: RcloneConfigDir,
        drives: SqliteCloudDriveRepository,
    ) -> Self {
        Self {
            engine,
            configs,
            drives,
        }
    }

    async fn prepare(&self, repo: &BackupRepo, snapshot: &SnapshotId) -> Result<NamedTempFile, DomainError> {
        let source = self.engine.repo_dir(repo).await?;
        let base = self.engine.cache.clone();
        let scratch = tokio::task::spawn_blocking(move || tempfile::tempdir_in(base))
            .await
            .map_err(io)?
            .map_err(io)?;
        let target = self.engine.restic(repo, scratch.path().join("repository"));
        target.ok(&["init"], Some(Duration::from_secs(300))).await?;
        target.copy_from(&source, snapshot).await?;
        let base = self.engine.cache.clone();
        tokio::task::spawn_blocking(move || {
            let mut file = NamedTempFile::new_in(base).map_err(io)?;
            {
                let mut archive = tar::Builder::new(file.as_file_mut());
                archive.follow_symlinks(false);
                archive
                    .append_dir_all("repository", scratch.path().join("repository"))
                    .map_err(io)?;
                archive.finish().map_err(io)?;
            }
            file.as_file_mut().rewind().map_err(io)?;
            Ok(file)
        })
        .await
        .map_err(io)?
    }

    pub(super) async fn writable_config(&self, id: CloudDriveId) -> Result<PathBuf, DomainError> {
        let drive = self.drives.get(id).await?;
        if drive.spec.read_only
            || drive.spec.provider != CloudProvider::GoogleDrive
            || !self.configs.exists(id).await?
        {
            return Err(DomainError::conflict(
                "backup_drive_unavailable",
                "choose a connected writable Google Drive",
            ));
        }
        Ok(self.configs.config_path(id))
    }
}

fn io(e: impl std::fmt::Display) -> DomainError {
    DomainError::external("backup export", e)
}

#[async_trait]
impl SnapshotExporter for PortableSnapshots {
    async fn download(&self, repo: &BackupRepo, snapshot: &SnapshotId) -> Result<ExportFile, DomainError> {
        // Unlink the temporary name before streaming. Even a disconnected browser releases the file.
        let file = self.prepare(repo, snapshot).await?.into_file();
        let file = tokio::fs::File::from_std(file);
        let size = file.metadata().await.map_err(io)?.len();
        Ok(ExportFile {
            size,
            body: ByteStream::new(ReaderStream::with_capacity(file, 64 * 1024)),
        })
    }

    async fn upload(
        &self,
        repo: &BackupRepo,
        snapshot: &SnapshotId,
        drive: CloudDriveId,
    ) -> Result<String, DomainError> {
        self.writable_config(drive).await?;
        let file = self.prepare(repo, snapshot).await?;
        let config = self.writable_config(drive).await?;
        let mut random = [0; 8];
        getrandom::fill(&mut random).map_err(io)?;
        let name = format!("lar-backup-{snapshot}-{:016x}.tar", u64::from_le_bytes(random));
        // rclone copyto can overwrite a single file despite --immutable. Use directory
        // copy so the destination comparison runs, with exactly one file in scope.
        let cache = self.engine.cache.clone();
        let archive = name.clone();
        let staging = tokio::task::spawn_blocking(move || {
            let staging = tempfile::tempdir_in(cache).map_err(io)?;
            file.persist_noclobber(staging.path().join(archive)).map_err(io)?;
            Ok::<_, DomainError>(staging)
        })
        .await
        .map_err(io)??;
        upload(&config, staging.path()).await?;
        Ok(format!("LarOS Backups/{name}"))
    }
}

/// Only a fixed remote name, a generated destination and a server-owned config reach rclone.
async fn upload(config: &Path, directory: &Path) -> Result<(), DomainError> {
    let failed =
        || DomainError::unavailable_rule("backup_upload_failed", "could not upload the encrypted archive");
    let mut command = tokio::process::Command::new("rclone");
    command
        .env_clear()
        .env(
            "PATH",
            "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
        )
        .args(["copy", "--immutable", "--checksum", "--config"])
        .arg(config)
        .arg(directory)
        .arg(format!("{RCLONE_REMOTE}:LarOS Backups"))
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let status = tokio::time::timeout(Duration::from_secs(6 * 3600), command.status())
        .await
        .map_err(|_| failed())?
        .map_err(|_| failed())?;
    if status.success() { Ok(()) } else { Err(failed()) }
}

#[cfg(test)]
mod tests {
    use super::upload;
    use std::fs;

    #[tokio::test]
    #[ignore = "requires rclone, uses only a local alias"]
    async fn uploads_without_overwriting_an_existing_archive() {
        let temp = tempfile::tempdir().unwrap();
        let config = temp.path().join("rclone.conf");
        let folder = temp.path().join("drive");
        fs::write(
            &config,
            format!("[lar]\ntype = alias\nremote = {}\n", folder.display()),
        )
        .unwrap();
        let staging = temp.path().join("export");
        fs::create_dir(&staging).unwrap();
        let input = staging.join("lar-backup-test.tar");
        fs::write(&input, b"archive").unwrap();
        upload(&config, &staging).await.unwrap();
        fs::write(&input, b"changed").unwrap();
        assert!(upload(&config, &staging).await.is_err());
        assert_eq!(
            fs::read(folder.join("LarOS Backups/lar-backup-test.tar")).unwrap(),
            b"archive"
        );
    }
}
