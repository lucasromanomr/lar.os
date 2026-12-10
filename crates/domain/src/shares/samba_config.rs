use async_trait::async_trait;

use crate::DomainError;

/// Port: LarOS's own Samba include file.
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
}
