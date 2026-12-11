//! New recovery codes when the old ones are used up or lost.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::account::AccountStore;
use lar_domain::auth::PasswordHasher;
use lar_domain::two_factor::{OneTimeCodes, TwoFactorStore};

use super::password::check_password;

/// Use case: after the password, replace every recovery code; the old ones stop working.
#[derive(Clone)]
pub struct RenewRecoveryCodes {
    store: Arc<dyn TwoFactorStore>,
    codes: Arc<dyn OneTimeCodes>,
    accounts: Arc<dyn AccountStore>,
    hasher: Arc<dyn PasswordHasher>,
}

impl std::fmt::Debug for RenewRecoveryCodes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenewRecoveryCodes").finish_non_exhaustive()
    }
}

impl RenewRecoveryCodes {
    pub fn new(
        store: Arc<dyn TwoFactorStore>,
        codes: Arc<dyn OneTimeCodes>,
        accounts: Arc<dyn AccountStore>,
        hasher: Arc<dyn PasswordHasher>,
    ) -> Self {
        Self {
            store,
            codes,
            accounts,
            hasher,
        }
    }

    pub async fn execute(&self, user_id: i64, password: &str) -> Result<Vec<String>, DomainError> {
        check_password(&*self.accounts, &*self.hasher, user_id, password).await?;
        if !self.store.record(user_id).await?.is_some_and(|r| r.enabled) {
            return Err(DomainError::conflict("two_factor_off", "two-factor is off"));
        }
        let recovery = self.codes.new_recovery_codes()?;
        let hashes: Vec<String> = recovery.iter().map(|c| self.codes.recovery_hash(c)).collect();
        self.store.replace_recovery_codes(user_id, &hashes).await?;
        Ok(recovery)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::two_factor::fakes::TwoFactorFakes;

    #[tokio::test]
    async fn replaces_the_codes_only_when_on() {
        let f = TwoFactorFakes::new().await;
        let renew = f.renew();
        let err = renew.execute(1, "old-password").await.unwrap_err();
        assert_eq!(err.code(), Some("two_factor_off"));
        let f = TwoFactorFakes::enabled().await;
        let codes = f.renew().execute(1, "old-password").await.unwrap();
        assert_eq!(codes.len(), 10);
        assert_eq!(f.store.recovery_codes_left(1).await.unwrap(), 10);
    }
}
