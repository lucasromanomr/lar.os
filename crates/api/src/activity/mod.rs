//! Activity timeline: the middleware that records every change, and `GET /api/v1/activity`.

mod list;
mod record;

use axum::Router;
use axum::routing::get;
use lar_application::activity::{ListActivity, RecordChange};

pub use list::{ActivityChangeDto, ActivityPageDto};
pub use record::record_changes;

/// Use cases of the activity feature.
#[derive(Debug, Clone)]
pub struct ActivityState {
    pub list: ListActivity,
    pub record: RecordChange,
}

/// Routes under `/api/v1/activity` (admins only).
pub fn routes(state: ActivityState) -> Router {
    Router::new().route("/", get(list::handle)).with_state(state)
}
