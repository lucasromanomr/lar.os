//! First step of turning two-factor on: a new key to scan.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::account::AccountStore;
use lar_domain::auth::{PasswordHasher, User};
use lar_domain::two_factor::{OneTimeCodes, TwoFactorStore};

use super::password::check_password;

/// The key the user adds to an authenticator app: as a QR code (`uri`) or typed (`secret`).
#[derive(Debug, Clone)]
pub struct SetupKey {
    pub secret: String,
    pub uri: String,
}

/// Use case: after the password, make a pending key. Sign-in does not ask for codes until
/// [`super::ConfirmSetup`] sees the first one.
#[derive(Clone)]
pub struct BeginSetup {
    store: Arc<dyn TwoFactorStore>,
    codes: Arc<dyn OneTimeCodes>,
    accounts: Arc<dyn AccountStore>,
    hasher: Arc<dyn PasswordHasher>,
}

impl std::fmt::Debug for BeginSetup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BeginSetup").finish_non_exhaustive()
    }
}

impl BeginSetup {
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

    pub async fn execute(&self, user: &User, password: &str) -> Result<SetupKey, DomainError> {
        check_password(&*self.accounts, &*self.hasher, user.id, password).await?;
        if self.store.record(user.id).await?.is_some_and(|r| r.enabled) {
            return Err(DomainError::conflict(
                "two_factor_already_on",
                "two-factor is already on",
            ));
        }
        let secret = self.codes.new_secret()?;
        self.store.save_pending(user.id, &secret).await?;
        let uri = self.codes.setup_uri(&secret, user.username.as_str())?;
        Ok(SetupKey {
            secret: secret.as_str().to_owned(),
            uri,
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::two_factor::fakes::TwoFactorFakes;

    #[tokio::test]
    async fn needs_the_password_and_leaves_sign_in_alone() {
        let f = TwoFactorFakes::new().await;
        let err = f.begin().execute(&f.user(), "nope").await.unwrap_err();
        assert_eq!(err.code(), Some("account_wrong_password"));
        let key = f.begin().execute(&f.user(), "old-password").await.unwrap();
        assert!(key.uri.contains(&key.secret));
        assert!(!f.store.record(1).await.unwrap().unwrap().enabled);
    }

    #[tokio::test]
    async fn refuses_when_already_on() {
        let f = TwoFactorFakes::enabled().await;
        let err = f.begin().execute(&f.user(), "old-password").await.unwrap_err();
        assert_eq!(err.code(), Some("two_factor_already_on"));
    }
}
