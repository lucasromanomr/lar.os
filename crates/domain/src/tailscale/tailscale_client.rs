//! Port to the Tailscale client on the server.

use async_trait::async_trait;

use super::{TailscaleStatus, UpOptions};
use crate::DomainError;
use crate::certificates::Issued;

/// Port: drives the official `tailscale` client.
#[async_trait]
pub trait TailscaleClient: Send + Sync {
    /// Current state. Never fails for "not installed" or "service down": those are states.
    async fn status(&self) -> Result<TailscaleStatus, DomainError>;
    /// Installs the client with Tailscale's official installer and starts the service.
    async fn install(&self) -> Result<(), DomainError>;
    /// Enables and starts the `tailscaled` service.
    async fn start_service(&self) -> Result<(), DomainError>;
    /// Brings the node up with exactly these options. Without an auth key it
    /// returns once the sign-in has started; the link then shows in [`Self::status`].
    async fn up(&self, options: &UpOptions) -> Result<(), DomainError>;
    /// Disconnects but stays signed in.
    async fn down(&self) -> Result<(), DomainError>;
    /// Signs out of the tailnet.
    async fn logout(&self) -> Result<(), DomainError>;
    /// Gets the certificate for the machine's `ts.net` name from Tailscale.
    async fn certificate(&self, dns_name: &str) -> Result<Issued, DomainError>;
}
