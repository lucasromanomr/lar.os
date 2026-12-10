use async_trait::async_trait;

use super::Catalog;
use crate::DomainError;

/// Port: downloads the store's catalog and converts it to our own format.
/// Apps the source describes badly are left out, not fatal.
#[async_trait]
pub trait CatalogSource: Send + Sync {
    async fn fetch(&self) -> Result<Catalog, DomainError>;
}
