//! Port: listeners that serve an app's page for a LarOS window (see
//! `docs/features/app-page-windows.md`).

use async_trait::async_trait;

use crate::DomainError;

/// How the browser reaches a frame listener: the same scheme as LarOS's own page,
/// or the browser blocks the frame as mixed content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FrameScheme {
    Http,
    Https,
}

/// Opens, once per app port and scheme, a listener that proxies the app's page.
#[async_trait]
pub trait FrameListeners: Send + Sync {
    /// The port serving the app that listens on `app_port`; the same port on later calls.
    /// `Unavailable` for HTTPS when LarOS has no HTTPS listener.
    async fn open(&self, app_port: u16, scheme: FrameScheme) -> Result<u16, DomainError>;
}
