//! Port to the machine's OpenSSH server.

use async_trait::async_trait;

use super::SshStatus;
use crate::DomainError;

/// Port: the OpenSSH server and LarOS's rule file in its configuration.
#[async_trait]
pub trait SshService: Send + Sync {
    /// Current state. A machine without `sshd` answers `installed: false`, not an error.
    async fn status(&self) -> Result<SshStatus, DomainError>;
    /// Starts the service and enables it at boot (`on`), or stops and disables
    /// it. Stopping never ends sessions that are already open.
    async fn set_running(&self, on: bool) -> Result<(), DomainError>;
    /// Puts in place (`on`) or removes the rule that refuses sign-ins from
    /// outside the tailnet. The new configuration is checked before it counts;
    /// open sessions are kept either way.
    async fn set_tailnet_only(&self, on: bool) -> Result<(), DomainError>;
}
