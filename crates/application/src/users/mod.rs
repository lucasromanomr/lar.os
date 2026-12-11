//! Use cases of managing accounts. Only administrators reach them (the API checks the role);
//! the rules here keep an administrator from locking themselves or everyone out.

mod create_user;
mod delete_user;
mod list_users;
mod reset_user_password;
mod update_user_role;

#[cfg(test)]
pub(crate) mod fakes;

pub use create_user::CreateUser;
pub use delete_user::DeleteUser;
pub use list_users::ListUsers;
pub use reset_user_password::ResetUserPassword;
pub use update_user_role::UpdateUserRole;

use lar_domain::DomainError;
use lar_domain::auth::Password;

/// A new password that follows the rules, as a rule the UI can word.
fn new_password(raw: &str) -> Result<Password, DomainError> {
    Password::parse(raw).map_err(|_| {
        DomainError::invalid("users_password_too_short", "the password is too short")
            .with("min", Password::MIN_CHARS)
    })
}

fn last_admin() -> DomainError {
    DomainError::conflict("users_last_admin", "the server needs at least one administrator")
}
