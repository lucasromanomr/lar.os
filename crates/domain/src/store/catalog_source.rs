use async_trait::async_trait;

use super::{Catalog, SourceKind, StoreSource};
use crate::DomainError;

/// A catalog just read from a source, with the layout its archive turned out to have.
#[derive(Debug, Clone)]
pub struct FetchedCatalog {
    pub catalog: Catalog,
    pub kind: SourceKind,
}

/// Port: reads a remote catalog of apps, such as a CasaOS or umbrelOS app store.
#[async_trait]
pub trait CatalogSource: Send + Sync {
    /// Downloads `source`'s catalog, its apps marked with the source's id. The
    /// layout is recognised from the archive, whatever `source.kind` says.
    /// With the `etag` of the catalog already held, returns `None` when the
    /// source says nothing changed.
    async fn fetch(
        &self,
        source: &StoreSource,
        etag: Option<&str>,
    ) -> Result<Option<FetchedCatalog>, DomainError>;
}
