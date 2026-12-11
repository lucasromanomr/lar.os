//! Routes under `/api/v1/ssh`: the SSH server switch and its tailnet-only
//! option in Settings > Advanced (`docs/features/ssh.md`).

mod get;
mod update;

use axum::Router;
use axum::routing::get;
use lar_application::ssh::{GetSshAccess, SshAccess, UpdateSshAccess};
use serde::Serialize;
use ts_rs::TS;

pub use update::SshSettingsDto;

/// Use cases of the SSH feature.
#[derive(Debug, Clone)]
pub struct SshState {
    pub get: GetSshAccess,
    pub update: UpdateSshAccess,
}

/// Routes under `/api/v1/ssh`.
pub fn routes(state: SshState) -> Router {
    Router::new()
        .route("/", get(get::handle).put(update::handle))
        .with_state(state)
}

/// The SSH server as the group shows it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SshAccessDto {
    /// An OpenSSH server exists on the machine; without it the group only says so.
    pub installed: bool,
    /// Running now and enabled at boot: the switch's position.
    pub enabled: bool,
    pub running: bool,
    pub enabled_at_boot: bool,
    /// Sign-ins only from the tailnet.
    pub tailnet_only: bool,
    /// This server has a tailnet address now, so the restriction can be turned on.
    pub tailnet_connected: bool,
}

impl From<SshAccess> for SshAccessDto {
    fn from(a: SshAccess) -> Self {
        Self {
            installed: a.status.installed,
            enabled: a.status.settings().enabled,
            running: a.status.running,
            enabled_at_boot: a.status.enabled_at_boot,
            tailnet_only: a.status.tailnet_only,
            tailnet_connected: a.tailnet_connected,
        }
    }
}
