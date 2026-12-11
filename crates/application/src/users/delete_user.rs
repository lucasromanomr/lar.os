use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::User;
use lar_domain::users::UserAdmin;

use super::last_admin;

/// Use case: remove an account with its sessions and profile. Not one's own, and never
/// the last administrator.
#[derive(Clone)]
pub struct DeleteUser {
    users: Arc<dyn UserAdmin>,
}

impl std::fmt::Debug for DeleteUser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeleteUser").finish_non_exhaustive()
    }
}

impl DeleteUser {
    pub fn new(users: Arc<dyn UserAdmin>) -> Self {
        Self { users }
    }

    pub async fn execute(&self, actor: &User, id: i64) -> Result<(), DomainError> {
        if actor.id == id {
            return Err(DomainError::conflict(
                "users_delete_self",
                "you cannot remove your own account",
            ));
        }
        if !self.users.delete(id).await? {
            return Err(last_admin());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::users::fakes::UsersFakes;
    use lar_domain::auth::Role;

    #[tokio::test]
    async fn removes_others_but_not_oneself_or_the_last_admin() {
        let f = UsersFakes::with_admin();
        let ana = f.add("ana", Role::Member).await;
        let delete = DeleteUser::new(f.users.clone());
        delete.execute(&f.admin, ana.id).await.unwrap();
        assert!(f.users.find(ana.id).await.unwrap().is_none());
        assert!(matches!(
            delete.execute(&f.admin, ana.id).await,
            Err(DomainError::NotFound(_))
        ));
        let own = delete.execute(&f.admin, f.admin.id).await.unwrap_err();
        assert_eq!(own.code(), Some("users_delete_self"));
        let ghost = User {
            id: 99,
            ..f.admin.clone()
        };
        let last = delete.execute(&ghost, f.admin.id).await.unwrap_err();
        assert_eq!(last.code(), Some("users_last_admin"));
    }
}
