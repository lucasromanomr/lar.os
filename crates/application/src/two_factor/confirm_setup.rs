//! Second step of turning two-factor on: the first code proves the app has the key.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::two_factor::{OneTimeCodes, TwoFactorStore};

/// Use case: check the first code from the app, turn two-factor on and hand out the
/// recovery codes, shown this once.
#[derive(Clone)]
pub struct ConfirmSetup {
    store: Arc<dyn TwoFactorStore>,
    codes: Arc<dyn OneTimeCodes>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for ConfirmSetup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConfirmSetup").finish_non_exhaustive()
    }
}

impl ConfirmSetup {
    pub fn new(store: Arc<dyn TwoFactorStore>, codes: Arc<dyn OneTimeCodes>, clock: Arc<dyn Clock>) -> Self {
        Self { store, codes, clock }
    }

    /// Returns the recovery codes in the form the user types them.
    pub async fn execute(&self, user_id: i64, code: &str) -> Result<Vec<String>, DomainError> {
        let Some(record) = self.store.record(user_id).await?.filter(|r| !r.enabled) else {
            return Err(DomainError::conflict(
                "two_factor_not_started",
                "start the setup again",
            ));
        };
        let step = self.codes.matching_step(&record.secret, code, self.clock.now())?;
        let accepted = match step {
            Some(step) => self.store.accept_step(user_id, step).await?,
            None => false,
        };
        if !accepted {
            return Err(DomainError::invalid("two_factor_wrong_code", "the code is wrong"));
        }
        let recovery = self.codes.new_recovery_codes()?;
        let hashes: Vec<String> = recovery.iter().map(|c| self.codes.recovery_hash(c)).collect();
        if !self.store.enable(user_id, &hashes).await? {
            return Err(DomainError::conflict(
                "two_factor_not_started",
                "start the setup again",
            ));
        }
        Ok(recovery)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::two_factor::fakes::{GOOD_CODE, TwoFactorFakes};

    #[tokio::test]
    async fn the_first_right_code_turns_it_on() {
        let f = TwoFactorFakes::new().await;
        let err = f.confirm().execute(1, GOOD_CODE).await.unwrap_err();
        assert_eq!(err.code(), Some("two_factor_not_started"));
        f.begin().execute(&f.user(), "old-password").await.unwrap();
        let err = f.confirm().execute(1, "000000").await.unwrap_err();
        assert_eq!(err.code(), Some("two_factor_wrong_code"));
        let codes = f.confirm().execute(1, GOOD_CODE).await.unwrap();
        assert_eq!(codes.len(), 10);
        assert!(f.store.record(1).await.unwrap().unwrap().enabled);
        assert_eq!(f.store.recovery_codes_left(1).await.unwrap(), 10);
    }
}
