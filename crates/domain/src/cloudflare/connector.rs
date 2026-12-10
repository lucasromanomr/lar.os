//! Port to the `cloudflared` connector LarOS runs for the tunnel.

use async_trait::async_trait;

use super::TunnelToken;
use crate::DomainError;

/// What the connector process is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorState {
    /// No connector exists.
    Absent,
    Running,
    /// Crashing and being restarted (often a revoked token).
    Restarting,
    Stopped,
    /// Docker itself is not reachable.
    DockerUnavailable,
}

/// Port: runs the connector as a container owned by LarOS.
#[async_trait]
pub trait TunnelConnector: Send + Sync {
    async fn state(&self) -> Result<ConnectorState, DomainError>;
    /// Replaces any existing connector with one running `token`.
    async fn start(&self, token: &TunnelToken) -> Result<(), DomainError>;
    /// Removes the connector; a missing one is fine.
    async fn stop(&self) -> Result<(), DomainError>;
}
