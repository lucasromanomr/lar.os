//! Administrators' side: who has two-factor on, and the way back in for a lost phone.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::two_factor::TwoFactorStore;

/// Use case: ids of the users whose sign-in asks for a code.
#[derive(Clone)]
pub struct ListTwoFactorUsers {
    store: Arc<dyn TwoFactorStore>,
}

impl std::fmt::Debug for ListTwoFactorUsers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListTwoFactorUsers").finish_non_exhaustive()
    }
}

impl ListTwoFactorUsers {
    pub fn new(store: Arc<dyn TwoFactorStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self) -> Result<Vec<i64>, DomainError> {
        self.store.enabled_users().await
    }
}

/// Use case: an administrator turns two-factor off for another user who lost both the
/// phone and the recovery codes. Not for oneself: that goes through the password.
#[derive(Clone)]
pub struct ResetTwoFactor {
    store: Arc<dyn TwoFactorStore>,
}

impl std::fmt::Debug for ResetTwoFactor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResetTwoFactor").finish_non_exhaustive()
    }
}

impl ResetTwoFactor {
    pub fn new(store: Arc<dyn TwoFactorStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, admin_id: i64, user_id: i64) -> Result<(), DomainError> {
        if admin_id == user_id {
            return Err(DomainError::invalid(
                "two_factor_reset_own",
                "turn your own two-factor off from your account",
            ));
        }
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
    async fn resets_others_but_not_oneself() {
        let f = TwoFactorFakes::enabled().await;
        let reset = ResetTwoFactor::new(f.store.clone());
        let err = reset.execute(1, 1).await.unwrap_err();
        assert_eq!(err.code(), Some("two_factor_reset_own"));
        assert_eq!(
            ListTwoFactorUsers::new(f.store.clone()).execute().await.unwrap(),
            vec![1]
        );
        reset.execute(2, 1).await.unwrap();
        assert!(
            ListTwoFactorUsers::new(f.store.clone())
                .execute()
                .await
                .unwrap()
                .is_empty()
        );
    }
}
