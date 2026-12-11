//! Routes under `/api/v1/ups`: the UPS seen through NUT, its settings and the NUT setup.

mod dto;
mod get;
mod settings;
mod setup;

use axum::Router;
use axum::routing::{get, post, put};
use lar_application::ups::{GetUps, SetUpUps, UpdateUpsSettings};

pub use dto::{UpsDto, UpsReadingDto, UpsSettingsDto};

/// Use cases of the UPS feature.
#[derive(Debug, Clone)]
pub struct UpsState {
    pub get: GetUps,
    pub update: UpdateUpsSettings,
    pub set_up: SetUpUps,
}

/// Routes under `/api/v1/ups`.
pub fn routes(state: UpsState) -> Router {
    Router::new()
        .route("/", get(get::handle))
        .route("/settings", put(settings::handle))
        .route("/setup", post(setup::handle))
        .with_state(state)
}
