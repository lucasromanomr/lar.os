mod catalog;
mod catalog_cache;
mod catalog_merge;
mod catalog_source;
mod localized_text;
mod search_text;
mod source_catalogs;
mod store_app;
mod store_source;
mod store_sources;
mod system_access;
mod verification;

/// Store apps share the installed apps' id rules, so a store id can name a Compose project as is.
pub use crate::apps::AppId;
pub use catalog::{Catalog, LAROS_STORE, StoreCategory};
pub use catalog_cache::CatalogCache;
pub use catalog_merge::merge_catalogs;
pub use catalog_source::{CatalogSource, FetchedCatalog};
pub use localized_text::{Language, LocalizedText};
pub use search_text::SearchText;
pub use source_catalogs::SourceCatalogs;
pub use store_app::StoreApp;
pub use store_source::{SourceId, SourceKind, SourceUrl, StoreSource};
pub use store_sources::StoreSources;
pub use verification::{PlatformCheck, StoreVerification, TransferEstimate};
