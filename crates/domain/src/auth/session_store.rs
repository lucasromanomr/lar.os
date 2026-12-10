use std::time::SystemTime;

use async_trait::async_trait;

use super::{SessionToken, User};
use crate::DomainError;

/// Port: where sessions are kept. Implementations store only a hash of the token.
#[async_trait]
pub trait SessionStore: Send + Sync {
    /// Saves a session and drops every session already expired at `now`.
    async fn create(
        &self,
        token: &SessionToken,
        user_id: i64,
        now: SystemTime,
        expires_at: SystemTime,
    ) -> Result<(), DomainError>;
    /// The owner of the session, if it exists and has not expired at `now`.
    async fn find_user(&self, token: &SessionToken, now: SystemTime) -> Result<Option<User>, DomainError>;
    async fn delete(&self, token: &SessionToken) -> Result<(), DomainError>;
}
