use async_trait::async_trait;

use super::Password;
use crate::DomainError;

/// Port: one-way password hashing (slow on purpose).
#[async_trait]
pub trait PasswordHasher: Send + Sync {
    /// A self-describing hash string (algorithm, parameters and salt included).
    async fn hash(&self, password: &Password) -> Result<String, DomainError>;
    /// Whether `password` matches `hash`. Takes plain text: sign-in never checks the rules.
    /// With `None` (no such user) it spends the same time and answers `false`, so the
    /// response time does not reveal which usernames exist.
    async fn verify(&self, password: &str, hash: Option<&str>) -> Result<bool, DomainError>;
}
