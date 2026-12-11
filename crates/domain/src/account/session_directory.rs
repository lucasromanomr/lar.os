use std::time::SystemTime;

use async_trait::async_trait;

use super::{SessionClient, SessionInfo};
use crate::DomainError;
use crate::auth::SessionToken;

/// Port: the open sessions of a user, to list and end them.
#[async_trait]
pub trait SessionDirectory: Send + Sync {
    /// Records that the session of `token` was used at `now` from `client`.
    async fn touch(
        &self,
        token: &SessionToken,
        client: &SessionClient,
        now: SystemTime,
    ) -> Result<(), DomainError>;
    /// Sessions of `user_id` still valid at `now`, newest use first; `current` marks one.
    async fn list(
        &self,
        user_id: i64,
        current: &SessionToken,
        now: SystemTime,
    ) -> Result<Vec<SessionInfo>, DomainError>;
    /// Ends session `id` if it belongs to `user_id`. `NotFound` otherwise.
    async fn revoke(&self, user_id: i64, id: i64) -> Result<(), DomainError>;
    /// Ends every session of `user_id` except `keep`; answers how many ended.
    async fn revoke_others(&self, user_id: i64, keep: &SessionToken) -> Result<u64, DomainError>;
}
