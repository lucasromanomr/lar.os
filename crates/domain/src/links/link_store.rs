use async_trait::async_trait;

use super::{Link, NewLink};
use crate::DomainError;

/// Port: saved link shortcuts.
#[async_trait]
pub trait LinkStore: Send + Sync {
    /// Every link, oldest first (the order they appear on the desktop).
    async fn list(&self) -> Result<Vec<Link>, DomainError>;
    /// Saves a link at the end.
    async fn add(&self, link: &NewLink) -> Result<Link, DomainError>;
    /// Changes a link's title and address. `NotFound` when there is no such link.
    async fn update(&self, id: i64, link: &NewLink) -> Result<Link, DomainError>;
    /// Forgets a link. `NotFound` when there is no such link.
    async fn remove(&self, id: i64) -> Result<(), DomainError>;
}
