use std::sync::Arc;

use async_trait::async_trait;

use super::Catalog;
use crate::DomainError;

/// Port: the last catalog fetched, kept in memory and on disk so the store
/// works offline and right after a restart.
#[async_trait]
pub trait CatalogCache: Send + Sync {
    /// Reads the saved catalog from disk into memory. `None` when nothing was saved yet.
    async fn load(&self) -> Result<Option<Arc<Catalog>>, DomainError>;
    /// Saves a new catalog to disk and makes it the current one.
    async fn save(&self, catalog: Catalog) -> Result<Arc<Catalog>, DomainError>;
    /// The catalog in memory, without touching the disk.
    fn current(&self) -> Option<Arc<Catalog>>;
}
