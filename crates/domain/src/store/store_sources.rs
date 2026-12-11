use async_trait::async_trait;

use super::{SourceId, StoreSource};
use crate::DomainError;

/// Port: the list of sources the store reads, the built-in one first.
#[async_trait]
pub trait StoreSources: Send + Sync {
    /// Every source, the built-in one first, then in the order they were added.
    async fn list(&self) -> Result<Vec<StoreSource>, DomainError>;
    /// Saves a new outside source. `Conflict` when its id or address is taken.
    async fn add(&self, source: &StoreSource) -> Result<(), DomainError>;
    /// Turns a source on or off. `NotFound` for an unknown id.
    async fn set_enabled(&self, id: &SourceId, enabled: bool) -> Result<(), DomainError>;
    /// Forgets an outside source. `NotFound` for an unknown id.
    async fn remove(&self, id: &SourceId) -> Result<(), DomainError>;
}
