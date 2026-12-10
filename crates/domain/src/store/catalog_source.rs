use async_trait::async_trait;

use super::Catalog;
use crate::DomainError;

/// Port: a remote catalog of apps, such as the CasaOS app store.
#[async_trait]
pub trait CatalogSource: Send + Sync {
    /// Downloads the catalog. With the `etag` of the catalog already held,
    /// returns `None` when the source says nothing changed.
    async fn fetch(&self, etag: Option<&str>) -> Result<Option<Catalog>, DomainError>;
}
