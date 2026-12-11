use std::sync::Arc;

use async_trait::async_trait;

use super::{Catalog, SourceId};
use crate::DomainError;

/// Port: the last catalog downloaded from each source, kept on disk so a
/// source that fails to answer keeps offering what it had.
#[async_trait]
pub trait SourceCatalogs: Send + Sync {
    /// The saved catalog of `source`; `None` when there is none (or it is unreadable).
    async fn load(&self, source: &SourceId) -> Result<Option<Arc<Catalog>>, DomainError>;
    async fn save(&self, source: &SourceId, catalog: Catalog) -> Result<Arc<Catalog>, DomainError>;
    /// Deletes what was saved for `source`; nothing saved is fine.
    async fn remove(&self, source: &SourceId) -> Result<(), DomainError>;
}
