use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::{PasswordHasher, Role, User, Username};
use lar_domain::users::UserAdmin;

use super::new_password;

/// Use case: an administrator adds an account with a first password and a role.
#[derive(Clone)]
pub struct CreateUser {
    users: Arc<dyn UserAdmin>,
    hasher: Arc<dyn PasswordHasher>,
}

impl std::fmt::Debug for CreateUser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateUser").finish_non_exhaustive()
    }
}

impl CreateUser {
    pub fn new(users: Arc<dyn UserAdmin>, hasher: Arc<dyn PasswordHasher>) -> Self {
        Self { users, hasher }
    }

    pub async fn execute(&self, username: &str, password: &str, role: Role) -> Result<User, DomainError> {
        let name = Username::parse(username).map_err(|_| {
            DomainError::invalid(
                "users_name_invalid",
                "user names use 3 to 32 of a-z, 0-9, '_', '.' and '-'",
            )
        })?;
        let hash = self.hasher.hash(&new_password(password)?).await?;
        self.users.create(&name, &hash, role).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::users::fakes::UsersFakes;

    #[tokio::test]
    async fn adds_a_member_with_a_hashed_password() {
        let f = UsersFakes::with_admin();
        let user = f
            .create()
            .execute("Ana", "ana-password", Role::Member)
            .await
            .unwrap();
        assert_eq!(user.username.as_str(), "ana");
        assert_eq!(user.role, Role::Member);
        assert_eq!(f.users.hash_of(user.id), Some("hashed:ana-password".into()));
    }

    #[tokio::test]
    async fn refuses_bad_names_short_passwords_and_taken_names() {
        let f = UsersFakes::with_admin();
        let bad = f
            .create()
            .execute("a b", "ana-password", Role::Member)
            .await
            .unwrap_err();
        assert_eq!(bad.code(), Some("users_name_invalid"));
        let short = f
            .create()
            .execute("ana", "short", Role::Member)
            .await
            .unwrap_err();
        assert_eq!(short.code(), Some("users_password_too_short"));
        let taken = f
            .create()
            .execute("lucas", "ana-password", Role::Member)
            .await
            .unwrap_err();
        assert_eq!(taken.code(), Some("users_name_taken"));
    }
}
