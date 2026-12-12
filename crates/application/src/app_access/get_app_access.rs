use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::app_access::{AppAccessStore, GrantedApps};
use lar_domain::auth::User;

/// Use case: the apps a user may use. `None` means every app (administrators).
#[derive(Clone)]
pub struct GetAppAccess {
    store: Arc<dyn AppAccessStore>,
}

impl std::fmt::Debug for GetAppAccess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetAppAccess").finish_non_exhaustive()
    }
}

impl GetAppAccess {
    pub fn new(store: Arc<dyn AppAccessStore>) -> Self {
        Self { store }
    }

    /// The grants of the account `user_id`, as an administrator sees them in Settings.
    pub async fn granted(&self, user_id: i64) -> Result<GrantedApps, DomainError> {
        self.store.granted(user_id).await
    }

    /// What `user` may use: every app for an administrator, their grants for a member.
    pub async fn execute(&self, user: &User) -> Result<Option<GrantedApps>, DomainError> {
        if user.role.is_admin() {
            return Ok(None);
        }
        self.store.effective(user.id).await.map(Some)
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::auth::{Role, Username};

    use super::*;
    use crate::app_access::fakes::Grants;

    fn user(id: i64, role: Role) -> User {
        User {
            id,
            username: Username::parse("ana").unwrap(),
            role,
        }
    }

    #[tokio::test]
    async fn administrators_use_everything_and_members_their_grants() {
        let grants = Arc::new(Grants::default());
        let apps = GrantedApps::parse(["immich"]).unwrap();
        grants.replace(2, &apps).await.unwrap();
        let get = GetAppAccess::new(grants);
        assert_eq!(get.execute(&user(2, Role::Admin)).await.unwrap(), None);
        assert_eq!(get.execute(&user(2, Role::Member)).await.unwrap(), Some(apps));
        assert_eq!(
            get.execute(&user(3, Role::Member)).await.unwrap(),
            Some(GrantedApps::default())
        );
    }
}
