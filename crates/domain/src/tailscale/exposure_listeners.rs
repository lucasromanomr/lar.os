//! Port: LarOS's loopback listeners, one per exposure.

use async_trait::async_trait;

use crate::DomainError;
use crate::gateway::RouteId;

/// Opens and closes the `127.0.0.1` listeners Tailscale forwards to. Each one
/// serves a single gateway route, sign-in gate included.
#[async_trait]
pub trait ExposureListeners: Send + Sync {
    /// Starts a listener for `route_id`, on `preferred` when it is free, and
    /// returns the port it got.
    async fn open(&self, route_id: RouteId, preferred: Option<u16>) -> Result<u16, DomainError>;
    /// Stops the listener on `port`; unknown ports are ignored.
    fn close(&self, port: u16);
}
