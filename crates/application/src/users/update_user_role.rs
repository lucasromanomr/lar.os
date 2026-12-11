use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::{Role, User};
use lar_domain::users::UserAdmin;

use super::last_admin;

/// Use case: make an account an administrator or a member. An administrator cannot take
/// their own rights away, and the server always keeps one administrator.
#[derive(Clone)]
pub struct UpdateUserRole {
    users: Arc<dyn UserAdmin>,
}

impl std::fmt::Debug for UpdateUserRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateUserRole").finish_non_exhaustive()
    }
}

impl UpdateUserRole {
    pub fn new(users: Arc<dyn UserAdmin>) -> Self {
        Self { users }
    }

    pub async fn execute(&self, actor: &User, id: i64, role: Role) -> Result<(), DomainError> {
        if actor.id == id && role != actor.role {
            return Err(DomainError::conflict(
                "users_change_own_role",
                "you cannot change your own role",
            ));
        }
        if !self.users.set_role(id, role).await? {
            return Err(last_admin());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::users::fakes::UsersFakes;

    #[tokio::test]
    async fn promotes_and_demotes_others() {
        let f = UsersFakes::with_admin();
        let ana = f.add("ana", Role::Member).await;
        let update = UpdateUserRole::new(f.users.clone());
        update.execute(&f.admin, ana.id, Role::Admin).await.unwrap();
        assert_eq!(f.users.find(ana.id).await.unwrap().unwrap().role, Role::Admin);
        update.execute(&f.admin, ana.id, Role::Member).await.unwrap();
        assert_eq!(f.users.find(ana.id).await.unwrap().unwrap().role, Role::Member);
    }

    #[tokio::test]
    async fn never_own_role_nor_the_last_admin() {
        let f = UsersFakes::with_admin();
        let update = UpdateUserRole::new(f.users.clone());
        let own = update
            .execute(&f.admin, f.admin.id, Role::Member)
            .await
            .unwrap_err();
        assert_eq!(own.code(), Some("users_change_own_role"));
        // Seen from another (stale) admin session: the store keeps the last admin.
        let ghost = User {
            id: 99,
            ..f.admin.clone()
        };
        let last = update
            .execute(&ghost, f.admin.id, Role::Member)
            .await
            .unwrap_err();
        assert_eq!(last.code(), Some("users_last_admin"));
    }
}
