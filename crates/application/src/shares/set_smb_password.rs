use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::{UserRepository, Username};
use lar_domain::shares::{SambaUsers, SmbPassword, ensure_smb_user};

use super::SharesCoordinator;

/// Use case: set or change the password a LarOS user signs in to shares with.
/// Samba keeps it in its own database; LarOS never stores or logs it.
#[derive(Clone)]
pub struct SetSmbPassword {
    shares: SharesCoordinator,
    users: Arc<dyn UserRepository>,
    samba: Arc<dyn SambaUsers>,
}

impl std::fmt::Debug for SetSmbPassword {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetSmbPassword").finish_non_exhaustive()
    }
}

impl SetSmbPassword {
    pub fn new(
        shares: SharesCoordinator,
        users: Arc<dyn UserRepository>,
        samba: Arc<dyn SambaUsers>,
    ) -> Self {
        Self { shares, users, samba }
    }

    pub async fn execute(&self, user: Username, password: SmbPassword) -> Result<(), DomainError> {
        ensure_smb_user(&user)?;
        if self.users.find_credentials(&user).await?.is_none() {
            return Err(DomainError::NotFound(format!("user {user}")));
        }
        // Same lock as config changes: Samba's tools are never run side by side.
        let _guard = self.shares.lock().await;
        self.samba.set_password(&user, &password).await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::World;
    use super::*;

    fn set(world: &World) -> SetSmbPassword {
        SetSmbPassword::new(world.coordinator(), world.users(), world.samba_users.clone())
    }

    #[tokio::test]
    async fn hands_the_password_to_samba() {
        let world = World::new();
        set(&world)
            .execute(
                Username::parse("lucas").unwrap(),
                SmbPassword::parse("long enough").unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(world.samba_users.set_for(), ["lucas"]);
    }

    #[tokio::test]
    async fn unknown_or_unusable_users_are_refused() {
        let world = World::new();
        let pw = SmbPassword::parse("long enough").unwrap();
        let err = set(&world)
            .execute(Username::parse("ghost").unwrap(), pw.clone())
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)), "{err:?}");
        let err = set(&world)
            .execute(Username::parse("-rf").unwrap(), pw)
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)), "{err:?}");
        assert!(world.samba_users.set_for().is_empty());
    }
}
