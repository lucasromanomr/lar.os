use async_trait::async_trait;

use crate::DomainError;

/// What [`SambaConfig::add_include`] did to `smb.conf`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IncludeChange {
    /// `[global]` already included LarOS's file; nothing was written.
    AlreadyPresent,
    /// The line was added (after a backup of the old file).
    Added,
}

/// Port: LarOS's own Samba include file, and the one line of `smb.conf` that loads it.
#[async_trait]
pub trait SambaConfig: Send + Sync {
    /// Asks Samba whether `text` is a valid configuration, without using it.
    /// Rejected text is `Invalid`; Samba missing is `Unavailable`.
    async fn validate(&self, text: &str) -> Result<(), DomainError>;
    /// Replaces the include file with `text` in one atomic step.
    async fn install(&self, text: &str) -> Result<(), DomainError>;
    /// Where the include file lives, for the `include =` line.
    fn path(&self) -> &str;
    /// True when the main `smb.conf` includes our file.
    async fn is_included(&self) -> Result<bool, DomainError>;
    /// Adds `include = <path>` to the `[global]` section of the main `smb.conf`
    /// (see [`super::with_include`]), backed up first and checked by Samba
    /// before it replaces the file. On any failure the file is left as it was:
    /// missing is `NotFound`, refused by Samba is `Invalid`, Samba's checker
    /// missing is `Unavailable`.
    async fn add_include(&self) -> Result<IncludeChange, DomainError>;
}
