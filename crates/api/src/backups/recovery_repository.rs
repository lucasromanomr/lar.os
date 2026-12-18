//! Credentials for an existing backup repository, used only for this operation.

use lar_domain::DomainError;
use lar_domain::backups::{BackupPassword, BackupRepo};
use lar_domain::files::RelativePath;
use serde::Deserialize;
use ts_rs::TS;

/// Locates and unlocks existing backup copies for an inspection or restore.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RecoveryRepositoryDto {
    /// The repository folder in Files, for example `Volumes/Backup/LarOS`.
    pub folder: String,
    /// The existing repository password. It is not saved.
    pub password: String,
}

impl std::fmt::Debug for RecoveryRepositoryDto {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RecoveryRepositoryDto")
            .field("folder", &self.folder)
            .finish_non_exhaustive()
    }
}

impl RecoveryRepositoryDto {
    pub(super) fn parse(self) -> Result<BackupRepo, DomainError> {
        let folder = RelativePath::parse(&self.folder)?;
        if folder.is_root() {
            return Err(DomainError::invalid(
                "backup_folder_is_root",
                "pick the folder of Files that contains the backup copies",
            ));
        }
        Ok(BackupRepo {
            folder,
            password: BackupPassword::parse(&self.password)?,
        })
    }
}
