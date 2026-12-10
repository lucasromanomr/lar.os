//! Tailscale use cases: status, install, connect, disconnect, sign out and the
//! `ts.net` certificate.

mod connect;
mod disconnect;
mod get_status;
mod install;
mod logout;
mod refresh_certificate;
mod start_service;

#[cfg(test)]
mod fake;

pub use connect::ConnectTailscale;
pub use disconnect::DisconnectTailscale;
pub use get_status::GetTailscaleStatus;
pub use install::InstallTailscale;
pub use logout::LogoutTailscale;
pub use refresh_certificate::{RefreshTailscaleCertificate, TAILSCALE_CERTIFICATE_ID};
pub use start_service::StartTailscaleService;

use lar_domain::DomainError;
use lar_domain::tailscale::{TailscaleClient, TailscaleState};

/// Fails unless the client is installed and its service answers.
async fn require_service(client: &dyn TailscaleClient) -> Result<TailscaleState, DomainError> {
    let state = client.status().await?.state;
    match state {
        TailscaleState::NotInstalled => Err(DomainError::Invalid("Tailscale is not installed".into())),
        TailscaleState::MissingTun => Err(DomainError::Invalid(
            "this system has no /dev/net/tun, so Tailscale cannot run".into(),
        )),
        TailscaleState::ServiceDown => Err(DomainError::Unavailable("tailscaled")),
        other => Ok(other),
    }
}
