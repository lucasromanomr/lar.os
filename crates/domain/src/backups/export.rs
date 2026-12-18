//! An encrypted, portable repository containing exactly one selected copy.

use super::{BackupRepo, SnapshotId};
use crate::{DomainError, cloud_drives::CloudDriveId, files::ByteStream};
use async_trait::async_trait;

/// The file stays on disk until the HTTP body finishes or is dropped.
#[derive(Debug)]
pub struct ExportFile {
    /// Size of the completed tar archive.
    pub size: u64,
    /// Encrypted bytes, never a plaintext restic dump.
    pub body: ByteStream,
}

/// Produces a standalone copy with the source repository's password.
#[async_trait]
pub trait SnapshotExporter: Send + Sync + std::fmt::Debug {
    /// Prepares the archive and returns a streaming reader.
    async fn download(&self, repo: &BackupRepo, snapshot: &SnapshotId) -> Result<ExportFile, DomainError>;
    /// Sends the archive to a writable connected drive and returns its relative path.
    async fn upload(
        &self,
        repo: &BackupRepo,
        snapshot: &SnapshotId,
        drive: CloudDriveId,
    ) -> Result<String, DomainError>;
}
