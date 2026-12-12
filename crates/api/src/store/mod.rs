mod add_source;
mod get_app;
mod get_home;
mod list_apps;
mod list_categories;
mod list_sources;
mod refresh;
mod remove_source;
mod update_source;
mod verification;

use std::time::{SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::routing::{get, patch, post};
use lar_application::store::{
    AddStoreSource, GetStoreApp, GetStoreHome, ListCategories, ListStoreApps, ListStoreSources,
    RefreshCatalog, RemoveStoreSource, SetStoreSourceEnabled,
};
use lar_domain::DomainError;
use lar_domain::store::Language;
use serde::Deserialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

pub use add_source::AddStoreSourceRequest;
pub use get_app::StoreAppDto;
pub use get_home::StoreHomeDto;
pub use list_apps::StoreAppSummaryDto;
pub use list_categories::StoreCategoryDto;
pub use list_sources::StoreSourceDto;
pub use refresh::RefreshDto;
pub use update_source::UpdateStoreSourceRequest;
pub use verification::{PlatformCheckDto, StoreVerificationDto};

/// Use cases of the store feature.
#[derive(Debug, Clone)]
pub struct StoreState {
    pub home: GetStoreHome,
    pub list_apps: ListStoreApps,
    pub get_app: GetStoreApp,
    pub list_categories: ListCategories,
    pub refresh: RefreshCatalog,
    pub list_sources: ListStoreSources,
    pub add_source: AddStoreSource,
    pub set_source_enabled: SetStoreSourceEnabled,
    pub remove_source: RemoveStoreSource,
}

/// Routes under `/api/v1/store`.
pub fn routes(state: StoreState) -> Router {
    Router::new()
        .route("/", get(get_home::handle))
        .route("/apps", get(list_apps::handle))
        .route("/apps/{id}", get(get_app::handle))
        .route("/categories", get(list_categories::handle))
        .route("/refresh", post(refresh::handle))
        .route("/sources", get(list_sources::handle).post(add_source::handle))
        .route(
            "/sources/{id}",
            patch(update_source::handle).delete(remove_source::handle),
        )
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
