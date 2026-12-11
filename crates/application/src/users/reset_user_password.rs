use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::{PasswordHasher, User};
use lar_domain::users::UserAdmin;

use super::new_password;

/// Use case: an administrator sets a new password for someone who forgot theirs. That
/// person's sessions end. One's own password changes in Account, which asks for the old one.
#[derive(Clone)]
pub struct ResetUserPassword {
    users: Arc<dyn UserAdmin>,
    hasher: Arc<dyn PasswordHasher>,
}

impl std::fmt::Debug for ResetUserPassword {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResetUserPassword").finish_non_exhaustive()
    }
}

impl ResetUserPassword {
    pub fn new(users: Arc<dyn UserAdmin>, hasher: Arc<dyn PasswordHasher>) -> Self {
        Self { users, hasher }
    }

    pub async fn execute(&self, actor: &User, id: i64, password: &str) -> Result<(), DomainError> {
        if actor.id == id {
            return Err(DomainError::conflict(
                "users_reset_own_password",
                "change your own password in Account",
            ));
        }
        let hash = self.hasher.hash(&new_password(password)?).await?;
        self.users.reset_password(id, &hash).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::users::fakes::UsersFakes;
    use lar_domain::auth::Role;

    #[tokio::test]
    async fn sets_someone_elses_password() {
        let f = UsersFakes::with_admin();
        let ana = f.add("ana", Role::Member).await;
        let reset = ResetUserPassword::new(f.users.clone(), f.hasher());
        reset.execute(&f.admin, ana.id, "fresh-password").await.unwrap();
        assert_eq!(f.users.hash_of(ana.id), Some("hashed:fresh-password".into()));
        let own = reset
            .execute(&f.admin, f.admin.id, "fresh-password")
            .await
            .unwrap_err();
        assert_eq!(own.code(), Some("users_reset_own_password"));
        let short = reset.execute(&f.admin, ana.id, "short").await.unwrap_err();
        assert_eq!(short.code(), Some("users_password_too_short"));
    }
}
