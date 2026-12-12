use std::path::PathBuf;

use async_trait::async_trait;

use super::{BackupProfile, Snapshot, Subject, restorable_paths};
use crate::DomainError;
use crate::files::RelativePath;

/// The host paths one item is copied from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourcePaths {
    pub paths: Vec<PathBuf>,
    /// Paths under `paths` that are never copied (caches, older backups).
    pub excludes: Vec<PathBuf>,
    /// Paths the item uses but the backup leaves out, for the run report.
    pub skipped: Vec<PathBuf>,
}

/// Port: finds what an item is made of on this machine. For the settings it
/// also writes a consistent copy of the live database among the paths.
#[async_trait]
pub trait BackupSources: Send + Sync {
    async fn paths(&self, subject: &Subject) -> Result<SourcePaths, DomainError>;
    /// Current destinations allowed for this exact snapshot.
    async fn restore_targets(&self, snapshot: &Snapshot) -> Result<Vec<PathBuf>, DomainError> {
        let current = self.paths(&snapshot.subject).await?;
        Ok(restorable_paths(snapshot, &current.paths))
    }

    /// A disk can disappear between stopping an app and restarting it.
    async fn check_storage(&self, _id: &crate::apps::AppId) -> Result<(), DomainError> {
        Ok(())
    }

    /// Verify that the app still owns all managed sources before a required
    /// recovery point or a live restore. Unsupported adapters fail closed.
    async fn verify_app_paths(
        &self,
        _id: &crate::apps::AppId,
        _paths: &SourcePaths,
    ) -> Result<(), DomainError> {
        Err(DomainError::Forbidden)
    }

    /// Source paths for a run, applying its profile and excluding all repositories.
    async fn paths_for_backup(
        &self,
        subject: &Subject,
        _profile: BackupProfile,
        _destinations: &[RelativePath],
    ) -> Result<SourcePaths, DomainError> {
        self.paths(subject).await
    }
}
