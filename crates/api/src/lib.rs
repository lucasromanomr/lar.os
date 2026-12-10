//! Interface layer: turns HTTP into use-case calls and results into JSON.
//!
//! Handlers stay thin: parse, call one use case, map the result. DTOs here are
//! the public contract and never leak domain types to the wire directly.

pub mod error;
mod state;
pub mod system;
pub mod terminal;

use axum::Router;
use axum::routing::get;
use tower_http::trace::TraceLayer;

pub use error::ApiError;
pub use state::AppState;

/// Builds the whole HTTP app. The server crate decides where it listens.
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .nest("/api/v1/system", system::routes(state.system))
        .nest("/api/v1/terminal", terminal::routes(state.terminal))
        .layer(TraceLayer::new_for_http())
}
