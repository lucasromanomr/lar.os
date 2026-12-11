use async_trait::async_trait;

use super::{Catalog, StoreSource};
use crate::DomainError;

/// Port: reads a remote catalog of apps, such as a CasaOS app store.
#[async_trait]
pub trait CatalogSource: Send + Sync {
    /// Downloads `source`'s catalog, its apps marked with the source's id.
    /// With the `etag` of the catalog already held, returns `None` when the
    /// source says nothing changed.
    async fn fetch(&self, source: &StoreSource, etag: Option<&str>) -> Result<Option<Catalog>, DomainError>;
}
