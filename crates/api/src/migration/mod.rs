mod preview;

use axum::Router;
use axum::routing::get;
use lar_application::migration::PreviewMigration;

/// Use cases of the migration feature. Applying runs from the command line only
/// (`lar migrate legacy --apply`), where it can create the first account.
#[derive(Debug, Clone)]
pub struct MigrationState {
    pub preview_homeio: PreviewMigration,
}

/// Routes under `/api/v1/migration`.
pub fn routes(state: MigrationState) -> Router {
    Router::new()
        .route("/legacy", get(preview::handle))
        .route("/homeio", get(preview::handle))
        .with_state(state)
}
