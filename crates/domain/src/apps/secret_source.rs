//! Port: random secrets for the variables an app needs filled with one.

use crate::DomainError;

/// Makes random values for an app's signing and session secrets.
pub trait SecretSource: Send + Sync {
    /// A new secret: 32 random bytes as 64 lowercase hex characters.
    fn new_secret(&self) -> Result<String, DomainError>;
}
