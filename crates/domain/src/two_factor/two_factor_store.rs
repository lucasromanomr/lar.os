//! Port: where each user's authenticator key and recovery codes are kept.

use async_trait::async_trait;

use super::TotpSecret;
use crate::DomainError;

/// A user's authenticator key; `enabled` is false while setup waits for the first code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TotpRecord {
    /// The shared key.
    pub secret: TotpSecret,
    /// Whether sign-in asks for a code.
    pub enabled: bool,
}

/// Keeps authenticator keys and hashed recovery codes per user.
#[async_trait]
pub trait TwoFactorStore: Send + Sync {
    /// The user's key, finished or pending.
    async fn record(&self, user_id: i64) -> Result<Option<TotpRecord>, DomainError>;
    /// Stores a pending key, replacing an older pending one; does nothing once enabled.
    async fn save_pending(&self, user_id: i64, secret: &TotpSecret) -> Result<(), DomainError>;
    /// Turns the pending key on and replaces the recovery codes; false when nothing was pending.
    async fn enable(&self, user_id: i64, recovery_hashes: &[String]) -> Result<bool, DomainError>;
    /// Records `step` as used; false when it (or a later one) was used already, so a code
    /// works only once.
    async fn accept_step(&self, user_id: i64, step: u64) -> Result<bool, DomainError>;
    /// Spends an unused recovery code; false when there is none with that hash.
    async fn use_recovery_code(&self, user_id: i64, hash: &str) -> Result<bool, DomainError>;
    /// Replaces every recovery code of the user.
    async fn replace_recovery_codes(&self, user_id: i64, hashes: &[String]) -> Result<(), DomainError>;
    /// Unused recovery codes left.
    async fn recovery_codes_left(&self, user_id: i64) -> Result<u32, DomainError>;
    /// Removes the key and the recovery codes; false when there was none.
    async fn disable(&self, user_id: i64) -> Result<bool, DomainError>;
    /// Ids of users whose sign-in asks for a code.
    async fn enabled_users(&self) -> Result<Vec<i64>, DomainError>;
}
