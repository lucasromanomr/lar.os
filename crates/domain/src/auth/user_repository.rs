use async_trait::async_trait;

use super::{User, Username};
use crate::DomainError;

/// A user with the stored password hash, only for checking a sign-in.
#[derive(Clone)]
pub struct Credentials {
    pub user: User,
    pub password_hash: String,
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credentials")
            .field("user", &self.user)
            .finish_non_exhaustive()
    }
}

/// Port: where accounts are kept.
#[async_trait]
pub trait UserRepository: Send + Sync {
    async fn any_exists(&self) -> Result<bool, DomainError>;
    /// Creates the first account. Fails with `Conflict` if any account exists,
    /// atomically, so two first-run requests cannot both win.
    async fn create_first(&self, username: &Username, password_hash: &str) -> Result<User, DomainError>;
    async fn find_credentials(&self, username: &Username) -> Result<Option<Credentials>, DomainError>;
}
