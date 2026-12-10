mod get_summary;

use axum::Router;
use axum::routing::get;
use lar_application::system::GetSystemSummary;

/// Use cases of the system feature.
#[derive(Debug, Clone)]
pub struct SystemState {
    pub get_summary: GetSystemSummary,
}

/// Routes under `/api/v1/system`, bound to this feature's own state so tests
/// and other features never need the whole `AppState`.
pub fn routes(state: SystemState) -> Router {
    Router::new()
        .route("/summary", get(get_summary::handle))
        .with_state(state)
}
