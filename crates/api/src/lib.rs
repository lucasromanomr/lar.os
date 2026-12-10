//! Interface layer: turns HTTP into use-case calls and results into JSON.
//!
//! Handlers stay thin: parse, call one use case, map the result. DTOs here are
//! the public contract and never leak domain types to the wire directly.

pub mod auth;
pub mod error;
mod state;
pub mod system;

use axum::routing::get;
use axum::{Router, middleware};
use tower_http::trace::TraceLayer;

pub use error::ApiError;
pub use state::AppState;

/// Builds the whole HTTP app. The server crate decides where it listens.
pub fn router(state: AppState) -> Router {
    // Everything here needs a signed-in user. Features add their `.nest` lines to this group.
    let protected = Router::new()
        .nest("/api/v1/system", system::routes(state.system))
        .route_layer(middleware::from_fn_with_state(
            state.auth.clone(),
            auth::require_session,
        ));

    Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .nest("/api/v1/auth", auth::routes(state.auth))
        .merge(protected)
        .layer(TraceLayer::new_for_http())
}
