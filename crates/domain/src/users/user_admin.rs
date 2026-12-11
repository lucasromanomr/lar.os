use async_trait::async_trait;

use super::UserEntry;
use crate::DomainError;
use crate::auth::{Role, User, Username};

/// Port: the accounts of the server, for administrators to manage.
///
/// Changes that could leave the server without an administrator are refused by the
/// store itself, in the same statement that makes them, so two administrators acting
/// at once cannot both win: those methods answer `false` and change nothing.
#[async_trait]
pub trait UserAdmin: Send + Sync {
    /// Every account, oldest first.
    async fn list(&self) -> Result<Vec<UserEntry>, DomainError>;
    async fn find(&self, id: i64) -> Result<Option<User>, DomainError>;
    /// Adds an account. `Rule` `users_name_taken` when the name is in use.
    async fn create(&self, username: &Username, password_hash: &str, role: Role)
    -> Result<User, DomainError>;
    /// Changes the role; `false` when it would leave no administrator. `NotFound` for no such user.
    async fn set_role(&self, id: i64, role: Role) -> Result<bool, DomainError>;
    /// Replaces the password and ends every session of that user.
    async fn reset_password(&self, id: i64, password_hash: &str) -> Result<(), DomainError>;
    /// Removes the account with its sessions and profile; `false` when it is the last
    /// administrator. `NotFound` for no such user.
    async fn delete(&self, id: i64) -> Result<bool, DomainError>;
}
