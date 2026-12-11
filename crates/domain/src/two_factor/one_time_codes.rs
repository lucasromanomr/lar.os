//! Port: making and checking authenticator keys and recovery codes.

use std::time::SystemTime;

use super::TotpSecret;
use crate::DomainError;

/// Creates TOTP keys and recovery codes and checks codes against them. Behind a port because
/// it needs randomness and cryptography.
pub trait OneTimeCodes: Send + Sync {
    /// A fresh random key.
    fn new_secret(&self) -> Result<TotpSecret, DomainError>;
    /// The `otpauth://` text an authenticator app reads from a QR code.
    fn setup_uri(&self, secret: &TotpSecret, account: &str) -> Result<String, DomainError>;
    /// The time step `code` matches around `now` (one step of drift either way), or `None`.
    fn matching_step(
        &self,
        secret: &TotpSecret,
        code: &str,
        now: SystemTime,
    ) -> Result<Option<u64>, DomainError>;
    /// [`super::RECOVERY_CODES`] fresh recovery codes, as the user will type them.
    fn new_recovery_codes(&self) -> Result<Vec<String>, DomainError>;
    /// The stored form of a recovery code; formatting the user may add (case, dashes,
    /// spaces) does not change it.
    fn recovery_hash(&self, code: &str) -> String;
}
