use async_trait::async_trait;

use crate::DomainError;

/// How Samba is doing on this machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SambaStatus {
    /// Samba's server program is present.
    pub installed: bool,
    /// The SMB server answers.
    pub running: bool,
    /// The main `smb.conf` lacks the `include` line for LarOS's file, so shares
    /// are saved but not served.
    pub needs_include: bool,
}

/// What setting Samba up for LarOS did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SambaSetup {
    /// `smb.conf` was changed (false: it already included LarOS's file).
    pub changed: bool,
    /// Samba reloaded (or restarted) with the new configuration.
    pub reloaded: bool,
}

/// Port: the Samba server process.
#[async_trait]
pub trait SambaService: Send + Sync {
    /// True when Samba is installed. Never fails: a check that cannot run means no.
    async fn installed(&self) -> bool;
    /// True when the SMB server is running and answering.
    async fn running(&self) -> bool;
    /// Makes the running server read its configuration again.
    async fn reload(&self) -> Result<(), DomainError>;
    /// Ends every open connection to the share `name`, so clients reconnect
    /// under the current rules (a reload alone leaves them on the old ones).
    async fn close_share(&self, name: &str) -> Result<(), DomainError>;
    /// Starts (or restarts) the server through the service manager, for when
    /// it is not running and so cannot be asked to reload.
    async fn restart(&self) -> Result<(), DomainError>;
}
