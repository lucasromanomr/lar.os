use std::path::PathBuf;

use async_trait::async_trait;

use super::{BackupProfile, Subject};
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
