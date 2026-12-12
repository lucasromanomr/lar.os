use std::path::PathBuf;

use async_trait::async_trait;

use super::{BackupPassword, MemosCopy, Retention, Snapshot, SnapshotId, Subject, TrialFailure};
use crate::DomainError;
use crate::files::RelativePath;

/// A repository: the folder of Files that holds it and its password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupRepo {
    pub folder: RelativePath,
    pub password: BackupPassword,
}

/// What opening a plan's folder found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepoOpening {
    /// The folder was empty or missing; a new repository now lives there.
    Created,
    /// The folder already held a repository and the password opens it.
    Opened,
}

/// Result of one copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyStats {
    pub snapshot: SnapshotId,
    /// New data stored in the repository by this copy.
    pub added_bytes: u64,
}

/// Port: the backup program (restic). Answers `Unavailable("restic")` when it
/// is not installed. Folders of Files are resolved inside the files root.
#[async_trait]
pub trait BackupEngine: Send + Sync {
    /// Whether the program is installed.
    async fn available(&self) -> bool;
    /// Creates a repository in an empty or missing folder, or opens the one
    /// there (`backup_wrong_password`); any other content is
    /// `backup_folder_not_empty`.
    async fn open_or_init(&self, repo: &BackupRepo) -> Result<RepoOpening, DomainError>;
    /// Copies `paths` (skipping `excludes`) as one snapshot tagged for `subject`.
    async fn copy(
        &self,
        repo: &BackupRepo,
        subject: &Subject,
        paths: &[PathBuf],
        excludes: &[PathBuf],
    ) -> Result<CopyStats, DomainError>;
    /// Every snapshot LarOS made in the repository, newest first.
    async fn snapshots(&self, repo: &BackupRepo) -> Result<Vec<Snapshot>, DomainError>;
    /// Forgets the copies `retention` does not keep, per item, and frees their space.
    async fn thin(&self, repo: &BackupRepo, retention: &Retention) -> Result<(), DomainError>;
    /// Restores the whole snapshot below `target`, a new folder of Files.
    async fn restore_to(
        &self,
        repo: &BackupRepo,
        snapshot: &SnapshotId,
        target: &RelativePath,
    ) -> Result<(), DomainError>;
    /// Prepares the database from a settings copy in a private cache folder for offline recovery.
    async fn prepare_settings_recovery(
        &self,
        repo: &BackupRepo,
        snapshot: &Snapshot,
    ) -> Result<PathBuf, DomainError>;
    /// Puts `paths` of the snapshot back where they were; each current path is
    /// kept beside it as `<name>.before-restore-<stamp>`.
    async fn restore_in_place(
        &self,
        repo: &BackupRepo,
        snapshot: &SnapshotId,
        paths: &[PathBuf],
        stamp: &str,
    ) -> Result<(), DomainError>;
    /// Rehearses the fixed Memos recipe in isolation. Engines without a
    /// sandbox must skip it and never fall back to the installed app.
    async fn test_memos(&self, _repo: &BackupRepo, _copy: &MemosCopy<'_>) -> Result<(), TrialFailure> {
        Err(TrialFailure::Isolation)
    }
    /// Checks the repository's structure and reads back `read_percent` of its
    /// data; damage is `backup_repository_damaged`.
    async fn check(&self, repo: &BackupRepo, read_percent: u8) -> Result<(), DomainError>;
    /// Restores the whole snapshot into a scratch folder outside Files,
    /// verifies every file against the repository and removes the folder;
    /// a mismatch is `backup_test_restore_failed`.
    async fn test_restore(&self, repo: &BackupRepo, snapshot: &SnapshotId) -> Result<(), DomainError>;
}
