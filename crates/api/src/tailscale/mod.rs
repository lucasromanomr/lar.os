//! HTTP side of the Tailscale feature, under `/api/v1/tailscale`.

mod actions;
mod exposures;
mod install;
mod status;
mod up;

use axum::Router;
use axum::routing::{delete, get, post};
use lar_application::tailscale::{
    ConnectTailscale, CreateExposure, DeleteExposure, DisconnectTailscale, GetTailscaleStatus,
    InstallTailscale, ListExposures, LogoutTailscale, StartTailscaleService,
};

pub use exposures::{CreateExposureRequest, ExposureDto, ExposureModeDto};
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
    pub list_exposures: ListExposures,
    pub create_exposure: CreateExposure,
    pub delete_exposure: DeleteExposure,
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
        .route("/exposures", get(exposures::list).post(exposures::create))
        .route("/exposures/{id}", delete(exposures::delete))
        .with_state(state)
}
