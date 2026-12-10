//! Port: where the list of releases comes from.

use async_trait::async_trait;

use super::Release;
use crate::DomainError;

/// Lists the published releases of LarOS (GitHub Releases in production).
#[async_trait]
pub trait ReleaseFeed: Send + Sync {
    /// Recent releases, drafts and tags that are not `v<semver>` left out.
    /// Network and format failures are `DomainError::External`.
    async fn releases(&self) -> Result<Vec<Release>, DomainError>;
}
