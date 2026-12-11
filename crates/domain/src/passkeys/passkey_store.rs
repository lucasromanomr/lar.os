//! Port: where passkeys are kept.

use std::time::SystemTime;

use async_trait::async_trait;

use super::{NewPasskey, Passkey};
use crate::DomainError;
use crate::auth::User;

/// Keeps passkeys per user.
#[async_trait]
pub trait PasskeyStore: Send + Sync {
    /// The user's passkeys, oldest first.
    async fn list(&self, user_id: i64) -> Result<Vec<Passkey>, DomainError>;
    /// Adds one; `Conflict` when the credential id is already registered.
    async fn add(&self, passkey: &NewPasskey, now: SystemTime) -> Result<Passkey, DomainError>;
    /// The passkey with this credential id and its owner.
    async fn find(&self, credential_id: &[u8]) -> Result<Option<(Passkey, User)>, DomainError>;
    /// Stores the new counter and when it was used.
    async fn record_use(&self, id: i64, sign_count: u32, now: SystemTime) -> Result<(), DomainError>;
    /// Deletes one of the user's passkeys; false when there is none with that id.
    async fn delete(&self, user_id: i64, id: i64) -> Result<bool, DomainError>;
}
