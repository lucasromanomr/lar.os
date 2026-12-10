//! HTTP side of the Tailscale feature, under `/api/v1/tailscale`.

mod actions;
mod install;
mod status;
mod up;

use axum::Router;
use axum::routing::{get, post};
use lar_application::tailscale::{
    ConnectTailscale, DisconnectTailscale, GetTailscaleStatus, InstallTailscale, LogoutTailscale,
    StartTailscaleService,
};

pub use status::{TailscalePeerDto, TailscaleStateDto, TailscaleStatusDto};
pub use up::UpRequest;

/// Use cases of the Tailscale feature.
#[derive(Debug, Clone)]
pub struct TailscaleState {
    pub status: GetTailscaleStatus,
    pub install: InstallTailscale,
    pub start_service: StartTailscaleService,
    pub connect: ConnectTailscale,
    pub disconnect: DisconnectTailscale,
    pub logout: LogoutTailscale,
}

/// Routes under `/api/v1/tailscale`.
pub fn routes(state: TailscaleState) -> Router {
    Router::new()
        .route("/status", get(status::handle))
        .route("/install", post(install::handle))
        .route("/service", post(actions::start_service))
        .route("/up", post(up::handle))
        .route("/down", post(actions::down))
        .route("/logout", post(actions::logout))
        .with_state(state)
}
