use async_trait::async_trait;

use crate::DomainError;

use super::TransferPassword;

/// Port: encrypts and decrypts the settings file with a password.
#[async_trait]
pub trait SettingsSealer: Send + Sync {
    /// The sealed file.
    async fn seal(&self, plain: Vec<u8>, password: &TransferPassword) -> Result<Vec<u8>, DomainError>;
    /// The plain contents. A file that is not a LarOS settings file fails with
    /// `settings_transfer_not_a_file`, a wrong password with `settings_transfer_wrong_password`.
    async fn open(&self, sealed: Vec<u8>, password: &str) -> Result<Vec<u8>, DomainError>;
}

/// What an import replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    /// Groups of settings taken from the file.
    pub tables: u32,
}

/// Port: the settings part of LarOS's own state, out and back in.
#[async_trait]
pub trait SettingsSnapshot: Send + Sync {
    /// A self-contained copy of the settings, without sessions, history or anything tied to
    /// this machine's apps and disks.
    async fn export(&self) -> Result<Vec<u8>, DomainError>;
    /// Replaces the settings with the ones in `plain` (a copy made by [`Self::export`], possibly
    /// by another LarOS version) and signs everyone out.
    async fn import(&self, plain: Vec<u8>) -> Result<ImportReport, DomainError>;
}
