mod get_app;
mod list_apps;
mod refresh;
mod store_app;

use axum::Router;
use axum::routing::{get, post};
use lar_application::store::{GetStoreApp, ListCatalog, RefreshCatalog};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

pub use list_apps::CatalogDto;
pub use refresh::RefreshDto;
pub use store_app::{CategoryDto, StoreAppDetailDto, StoreAppDto, StorePortDto};

/// Use cases of the store feature.
#[derive(Debug, Clone)]
pub struct StoreState {
    pub list: ListCatalog,
    pub get: GetStoreApp,
    pub refresh: RefreshCatalog,
}

/// Routes under `/api/v1/store`.
pub fn routes(state: StoreState) -> Router {
    Router::new()
        .route("/apps", get(list_apps::handle))
        .route("/apps/{id}", get(get_app::handle))
        .route("/refresh", post(refresh::handle))
        .with_state(state)
}

fn rfc3339(unix_seconds: Option<i64>) -> Option<String> {
    OffsetDateTime::from_unix_timestamp(unix_seconds?)
        .ok()?
        .format(&Rfc3339)
        .ok()
}
