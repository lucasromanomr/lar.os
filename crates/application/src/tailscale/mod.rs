//! Tailscale use cases: status, install, connect, turn off and back on (with the
//! kept options and key), sign out and the `ts.net` certificate.

mod connect;
mod create_exposure;
mod delete_exposure;
mod disconnect;
mod exposure_lock;
mod forget_key;
mod get_status;
mod install;
mod list_exposures;
mod logout;
mod refresh_certificate;
mod restore_exposures;
mod resume;
mod saved_settings;
mod start_service;

#[cfg(test)]
pub(crate) mod fake;

pub use connect::ConnectTailscale;
pub use create_exposure::{CreateExposure, ExposureRequest};
pub use delete_exposure::DeleteExposure;
pub use disconnect::DisconnectTailscale;
pub use exposure_lock::ExposureLock;
pub use forget_key::ForgetTailscaleKey;
pub use get_status::GetTailscaleStatus;
pub use install::InstallTailscale;
pub use list_exposures::{ExposureView, ListExposures};
pub use logout::LogoutTailscale;
pub use refresh_certificate::{RefreshTailscaleCertificate, TAILSCALE_CERTIFICATE_ID};
pub use restore_exposures::RestoreExposures;
pub use resume::ResumeTailscale;
pub use saved_settings::{GetTailscaleSettings, TailscaleSettings};
pub use start_service::StartTailscaleService;

use lar_domain::DomainError;
use lar_domain::ssh::SshService;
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

/// Refuses to take the server off the tailnet while SSH only takes sign-ins
/// from it: nobody could reach SSH until Tailscale came back.
async fn refuse_if_ssh_needs_tailnet(ssh: &dyn SshService) -> Result<(), DomainError> {
    if ssh.status().await?.needs_tailnet() {
        return Err(DomainError::conflict(
            "tailscale_needed_by_ssh",
            "SSH only takes sign-ins over the tailnet; allow other networks before turning Tailscale off",
        ));
    }
    Ok(())
}
