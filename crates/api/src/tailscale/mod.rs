//! HTTP side of the Tailscale feature, under `/api/v1/tailscale`.

mod actions;
mod exposures;
mod install;
mod settings;
mod status;
mod up;

use axum::Router;
use axum::routing::{delete, get, post};
use lar_application::tailscale::{
    ConnectTailscale, CreateExposure, DeleteExposure, DisconnectTailscale, ForgetTailscaleKey,
    GetTailscaleSettings, GetTailscaleStatus, InstallTailscale, ListExposures, LogoutTailscale,
    ResumeTailscale, StartTailscaleService,
};

pub use exposures::{CreateExposureRequest, ExposureDto, ExposureModeDto};
pub use settings::TailscaleSettingsDto;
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
    pub resume: ResumeTailscale,
    pub settings: GetTailscaleSettings,
    pub forget_key: ForgetTailscaleKey,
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
        .route("/resume", post(actions::resume))
        .route("/settings", get(settings::handle))
        .route("/saved-key", delete(actions::forget_key))
        .route("/logout", post(actions::logout))
        .route("/exposures", get(exposures::list).post(exposures::create))
        .route("/exposures/{id}", delete(exposures::delete))
        .with_state(state)
}
