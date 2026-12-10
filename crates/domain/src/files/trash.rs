use std::time::SystemTime;

use async_trait::async_trait;

use super::{Entry, EntryKind, RelativePath};
use crate::DomainError;

/// Something deleted from the files root that can still be brought back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashItem {
    pub id: i64,
    pub original_path: RelativePath,
    pub name: String,
    pub kind: EntryKind,
    pub size_bytes: u64,
    pub trashed_at: SystemTime,
}

/// Port: the recycle bin. Moving the item and recording it happen together.
#[async_trait]
pub trait Trash: Send + Sync {
    async fn put(&self, path: &RelativePath) -> Result<TrashItem, DomainError>;
    /// Newest first.
    async fn list(&self) -> Result<Vec<TrashItem>, DomainError>;
    async fn restore(&self, id: i64) -> Result<Entry, DomainError>;
    async fn purge(&self, id: i64) -> Result<(), DomainError>;
}
