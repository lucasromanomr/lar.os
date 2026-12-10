mod get_summary;

use axum::Router;
use axum::routing::get;
use lar_application::system::GetSystemSummary;

use crate::AppState;

/// Use cases of the system feature.
#[derive(Debug, Clone)]
pub struct SystemState {
    pub get_summary: GetSystemSummary,
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/summary", get(get_summary::handle))
}
