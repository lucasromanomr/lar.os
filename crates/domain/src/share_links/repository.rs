use std::time::SystemTime;

use async_trait::async_trait;

use super::{ShareLink, ShareLinkDraft, ShareLinkId, ShareToken};
use crate::DomainError;

/// Port: saved share links and their unlock grants. Tokens are kept hashed.
#[async_trait]
pub trait ShareLinkRepository: Send + Sync {
    /// Saves a new link reachable with `token`.
    async fn create(&self, token: &ShareToken, draft: &ShareLinkDraft) -> Result<ShareLink, DomainError>;
    /// Every link, newest first.
    async fn list(&self) -> Result<Vec<ShareLink>, DomainError>;
    /// Deletes a link and its grants; `NotFound` when the id is unknown.
    async fn delete(&self, id: ShareLinkId) -> Result<(), DomainError>;
    /// The link `token` opens, whatever its state.
    async fn find_by_token(&self, token: &ShareToken) -> Result<Option<ShareLink>, DomainError>;
    /// Adds one download in a single atomic step, only while the link is not
    /// expired at `now` and below its limit. `false` when nothing was counted.
    async fn count_download(&self, id: ShareLinkId, now: SystemTime) -> Result<bool, DomainError>;
    /// Stores an unlock grant for `id` until `expires_at`, pruning expired grants.
    async fn add_grant(
        &self,
        id: ShareLinkId,
        grant: &ShareToken,
        now: SystemTime,
        expires_at: SystemTime,
    ) -> Result<(), DomainError>;
    /// Whether `grant` opens link `id` at `now`.
    async fn has_grant(
        &self,
        id: ShareLinkId,
        grant: &ShareToken,
        now: SystemTime,
    ) -> Result<bool, DomainError>;
}
