use async_trait::async_trait;

use super::{Avatar, DisplayName, Profile};
use crate::DomainError;

/// Port: profile data and the password hash of existing users.
#[async_trait]
pub trait AccountStore: Send + Sync {
    /// The profile of `user_id`; `NotFound` when the account is gone.
    async fn profile(&self, user_id: i64) -> Result<Profile, DomainError>;
    async fn set_display_name(&self, user_id: i64, name: Option<&DisplayName>) -> Result<(), DomainError>;
    /// Replaces the avatar, or removes it with `None`.
    async fn set_avatar(&self, user_id: i64, avatar: Option<&Avatar>) -> Result<(), DomainError>;
    async fn avatar(&self, user_id: i64) -> Result<Option<Avatar>, DomainError>;
    /// The stored password hash, to check the current password before a change.
    async fn password_hash(&self, user_id: i64) -> Result<String, DomainError>;
    async fn set_password_hash(&self, user_id: i64, hash: &str) -> Result<(), DomainError>;
}
