use async_trait::async_trait;

use super::{Entry, RelativePath};
use crate::DomainError;

/// Port: copies an item to a new place inside the files root.
#[async_trait]
pub trait FileCopier: Send + Sync {
    /// Copies the file, link or whole folder at `from` to `to`, which must not exist yet
    /// (`Conflict` otherwise). A failure leaves no half copy behind.
    async fn copy(&self, from: &RelativePath, to: &RelativePath) -> Result<Entry, DomainError>;
}
