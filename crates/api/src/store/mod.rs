mod get_app;
mod get_home;
mod list_apps;
mod list_categories;
mod refresh;

use std::time::{SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::routing::{get, post};
use lar_application::store::{GetStoreApp, GetStoreHome, ListCategories, ListStoreApps, RefreshCatalog};
use lar_domain::DomainError;
use lar_domain::store::Language;
use serde::Deserialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

pub use get_app::StoreAppDto;
pub use get_home::StoreHomeDto;
pub use list_apps::StoreAppSummaryDto;
pub use list_categories::StoreCategoryDto;
pub use refresh::RefreshDto;

/// Use cases of the store feature.
#[derive(Debug, Clone)]
pub struct StoreState {
    pub home: GetStoreHome,
    pub list_apps: ListStoreApps,
    pub get_app: GetStoreApp,
    pub list_categories: ListCategories,
    pub refresh: RefreshCatalog,
}

/// Routes under `/api/v1/store`.
pub fn routes(state: StoreState) -> Router {
    Router::new()
        .route("/", get(get_home::handle))
        .route("/apps", get(list_apps::handle))
        .route("/apps/{id}", get(get_app::handle))
        .route("/categories", get(list_categories::handle))
        .route("/refresh", post(refresh::handle))
        .with_state(state)
}

/// `?lang=pt-BR|en`; texts fall back to English. Default: pt-BR.
#[derive(Debug, Deserialize)]
pub struct LangQuery {
    lang: Option<String>,
}

impl LangQuery {
    fn language(&self) -> Result<Language, DomainError> {
        self.lang.as_deref().map_or(Ok(Language::default()), str::parse)
    }
}

/// Whole seconds in UTC.
fn rfc3339(t: SystemTime) -> String {
    let secs = t
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    OffsetDateTime::from_unix_timestamp(secs)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_owned())
}
