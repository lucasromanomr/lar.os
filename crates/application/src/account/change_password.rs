use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::account::{AccountStore, SessionDirectory};
use lar_domain::auth::{Password, PasswordHasher, SessionToken};

/// Use case: change one's own password after proving the current one. Every other
/// session of the user ends, so a stolen session or a device left signed in is cut off.
#[derive(Clone)]
pub struct ChangePassword {
    store: Arc<dyn AccountStore>,
    hasher: Arc<dyn PasswordHasher>,
    sessions: Arc<dyn SessionDirectory>,
}

impl std::fmt::Debug for ChangePassword {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChangePassword").finish_non_exhaustive()
    }
}

impl ChangePassword {
    pub fn new(
        store: Arc<dyn AccountStore>,
        hasher: Arc<dyn PasswordHasher>,
        sessions: Arc<dyn SessionDirectory>,
    ) -> Self {
        Self {
            store,
            hasher,
            sessions,
        }
    }

    /// `current_session` is kept open; the others end.
    // shortcut: no attempt limit; the caller already holds a session and argon2 is slow.
    pub async fn execute(
        &self,
        user_id: i64,
        current_session: &SessionToken,
        current_password: &str,
        new_password: &str,
    ) -> Result<(), DomainError> {
        let hash = self.store.password_hash(user_id).await?;
        if !self.hasher.verify(current_password, Some(&hash)).await? {
            return Err(DomainError::invalid(
                "account_wrong_password",
                "the current password is wrong",
            ));
        }
        let new = Password::parse(new_password).map_err(|_| {
            DomainError::invalid("account_password_too_short", "the new password is too short")
                .with("min", Password::MIN_CHARS)
        })?;
        let new_hash = self.hasher.hash(&new).await?;
        self.store.set_password_hash(user_id, &new_hash).await?;
        self.sessions.revoke_others(user_id, current_session).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::fakes::AccountFakes;

    #[tokio::test]
    async fn changes_it_and_ends_other_sessions() {
        let f = AccountFakes::default();
        let (mine, other) = (f.open_session(1, 1), f.open_session(1, 2));
        f.change_password()
            .execute(1, &mine, "old-password", "brand-new-pass")
            .await
            .unwrap();
        assert_eq!(f.store.password_hash(1).await.unwrap(), "hashed:brand-new-pass");
        assert!(f.sessions.is_open(&mine));
        assert!(!f.sessions.is_open(&other));
    }

    #[tokio::test]
    async fn wrong_current_password_changes_nothing() {
        let f = AccountFakes::default();
        let other = f.open_session(1, 2);
        let err = f
            .change_password()
            .execute(1, &f.open_session(1, 1), "guess", "brand-new-pass")
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("account_wrong_password"));
        assert_eq!(f.store.password_hash(1).await.unwrap(), "hashed:old-password");
        assert!(f.sessions.is_open(&other));
    }

    #[tokio::test]
    async fn short_new_password_is_a_rule() {
        let f = AccountFakes::default();
        let err = f
            .change_password()
            .execute(1, &f.open_session(1, 1), "old-password", "short")
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("account_password_too_short"));
    }
}
