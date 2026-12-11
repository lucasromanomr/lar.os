//! Routes under `/api/v1/factory-reset`: erase LarOS's own state, keeping the
//! user's files, after checking the signed-in user's password.

mod start;

use std::time::Duration;

use axum::Router;
use axum::routing::post;
use lar_application::factory_reset::FactoryReset;

pub use start::{FactoryResetDto, FactoryResetInputDto};

/// Use cases of the factory reset feature.
#[derive(Debug, Clone)]
pub struct FactoryResetState {
    pub reset: FactoryReset,
    /// Wait between answering `202` and stopping the apps, so the answer reaches the client.
    pub run_delay: Duration,
}

/// Routes under `/api/v1/factory-reset`.
pub fn routes(state: FactoryResetState) -> Router {
    Router::new().route("/", post(start::handle)).with_state(state)
}
