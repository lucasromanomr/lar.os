//! Tailscale use cases: status, install, connect, disconnect, sign out and the
//! `ts.net` certificate.

mod connect;
mod create_exposure;
mod delete_exposure;
mod disconnect;
mod exposure_lock;
mod get_status;
mod install;
mod list_exposures;
mod logout;
mod refresh_certificate;
mod restore_exposures;
mod start_service;

#[cfg(test)]
pub(crate) mod fake;

pub use connect::ConnectTailscale;
pub use create_exposure::{CreateExposure, ExposureRequest};
pub use delete_exposure::DeleteExposure;
pub use disconnect::DisconnectTailscale;
pub use exposure_lock::ExposureLock;
pub use get_status::GetTailscaleStatus;
pub use install::InstallTailscale;
pub use list_exposures::{ExposureView, ListExposures};
pub use logout::LogoutTailscale;
pub use refresh_certificate::{RefreshTailscaleCertificate, TAILSCALE_CERTIFICATE_ID};
pub use restore_exposures::RestoreExposures;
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
