//! Port to the Tailscale client on the server.

use async_trait::async_trait;

use super::{ServedPort, TailscaleStatus, UpOptions};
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
    /// The options the client runs with now, read from its own settings (they
    /// outlive `down`). The auth key is never part of them. `None` when the
    /// client cannot tell.
    async fn current_options(&self) -> Result<Option<UpOptions>, DomainError> {
        Ok(None)
    }
    /// Disconnects but stays signed in.
    async fn down(&self) -> Result<(), DomainError>;
    /// Signs out of the tailnet.
    async fn logout(&self) -> Result<(), DomainError>;
    /// Gets the certificate for the machine's `ts.net` name from Tailscale.
    async fn certificate(&self, dns_name: &str) -> Result<Issued, DomainError>;
    /// What Tailscale serves now (HTTPS ports to loopback targets).
    async fn served(&self) -> Result<Vec<ServedPort>, DomainError>;
    /// Every port Tailscale serves anything on, whoever set it up: web
    /// handlers of any kind and TCP forwards, not only LarOS's entries.
    async fn ports_in_use(&self) -> Result<Vec<u16>, DomainError>;
    /// Serves `entry` in the background (persisted by Tailscale), Funnel included when set.
    async fn serve(&self, entry: &ServedPort) -> Result<(), DomainError>;
    /// Stops serving `port` (and its Funnel).
    async fn unserve(&self, port: u16) -> Result<(), DomainError>;
}
