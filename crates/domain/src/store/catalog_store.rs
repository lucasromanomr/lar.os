use std::sync::Arc;

use async_trait::async_trait;

use super::Catalog;
use crate::DomainError;

/// Port: keeps the last good catalog, in memory and on disk, so the store works offline.
#[async_trait]
pub trait CatalogStore: Send + Sync {
    /// The catalog in use; empty when nothing was ever downloaded.
    fn current(&self) -> Arc<Catalog>;
    /// Makes `catalog` the one in use and keeps it for the next start.
    async fn replace(&self, catalog: Catalog) -> Result<(), DomainError>;
}
