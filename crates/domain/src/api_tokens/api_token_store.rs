use std::time::SystemTime;

use async_trait::async_trait;

use super::{ApiToken, ApiTokenGrant, ApiTokenSecret, NewApiToken};
use crate::DomainError;
use crate::auth::User;

/// Port: where tokens are kept. Implementations store only [`ApiTokenSecret::digest`].
#[async_trait]
pub trait ApiTokenStore: Send + Sync {
    /// Saves a token, unless its owner already holds `limit` tokens (`api_tokens_limit`).
    async fn create(&self, token: NewApiToken, limit: usize) -> Result<ApiToken, DomainError>;
    /// The owner's tokens, newest first.
    async fn list(&self, user_id: i64) -> Result<Vec<ApiToken>, DomainError>;
    /// Deletes one of the owner's tokens; `NotFound` for an unknown id or someone else's.
    async fn revoke(&self, user_id: i64, id: i64) -> Result<(), DomainError>;
    /// The owner (with their current role) and grant of a token that works at `now`, and
    /// records the use.
    async fn authenticate(
        &self,
        secret: &ApiTokenSecret,
        now: SystemTime,
    ) -> Result<Option<(User, ApiTokenGrant)>, DomainError>;
}
