//! Turning two-factor off for oneself.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::account::AccountStore;
use lar_domain::auth::PasswordHasher;
use lar_domain::two_factor::TwoFactorStore;

use super::password::check_password;

/// Use case: after the password, remove the key and the recovery codes.
#[derive(Clone)]
pub struct TurnOffTwoFactor {
    store: Arc<dyn TwoFactorStore>,
    accounts: Arc<dyn AccountStore>,
    hasher: Arc<dyn PasswordHasher>,
}

impl std::fmt::Debug for TurnOffTwoFactor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TurnOffTwoFactor").finish_non_exhaustive()
    }
}

impl TurnOffTwoFactor {
    pub fn new(
        store: Arc<dyn TwoFactorStore>,
        accounts: Arc<dyn AccountStore>,
        hasher: Arc<dyn PasswordHasher>,
    ) -> Self {
        Self {
            store,
            accounts,
            hasher,
        }
    }

    pub async fn execute(&self, user_id: i64, password: &str) -> Result<(), DomainError> {
        check_password(&*self.accounts, &*self.hasher, user_id, password).await?;
        self.store.disable(user_id).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::two_factor::fakes::TwoFactorFakes;

    #[tokio::test]
    async fn needs_the_password() {
        let f = TwoFactorFakes::enabled().await;
        let off = TurnOffTwoFactor::new(f.store.clone(), f.accounts.clone(), f.hasher());
        assert!(off.execute(1, "nope").await.is_err());
        off.execute(1, "old-password").await.unwrap();
        assert!(f.store.record(1).await.unwrap().is_none());
    }
}
