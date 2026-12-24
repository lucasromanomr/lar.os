//! The second sign-in step: the code after the password.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::{Clock, SessionReach, SessionStore, TokenSource};
use lar_domain::two_factor::{OneTimeCodes, TwoFactorStore};

use super::PendingSignIns;
use crate::auth::{SignedIn, start_session};

/// Use case: finish a sign-in with an authenticator code or a recovery code.
#[derive(Clone)]
pub struct FinishSignIn {
    pending: PendingSignIns,
    store: Arc<dyn TwoFactorStore>,
    codes: Arc<dyn OneTimeCodes>,
    sessions: Arc<dyn SessionStore>,
    clock: Arc<dyn Clock>,
    tokens: Arc<dyn TokenSource>,
}

impl std::fmt::Debug for FinishSignIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FinishSignIn").finish_non_exhaustive()
    }
}

impl FinishSignIn {
    pub fn new(
        pending: PendingSignIns,
        store: Arc<dyn TwoFactorStore>,
        codes: Arc<dyn OneTimeCodes>,
        sessions: Arc<dyn SessionStore>,
        clock: Arc<dyn Clock>,
        tokens: Arc<dyn TokenSource>,
    ) -> Self {
        Self {
            pending,
            store,
            codes,
            sessions,
            clock,
            tokens,
        }
    }

    /// Six digits are checked as an authenticator code, anything else as a recovery code.
    /// After five wrong codes, or five minutes, the password has to be typed again; after
    /// ten wrong codes for the same user within 15 minutes, every code is refused until
    /// the 15 minutes have passed.
    pub async fn execute(
        &self,
        challenge: &str,
        code: &str,
        reach: SessionReach,
    ) -> Result<SignedIn, DomainError> {
        let now = self.clock.now();
        let Some(user) = self.pending.attempt(challenge, now) else {
            return Err(DomainError::invalid(
                "two_factor_challenge_expired",
                "the sign-in expired; type the password again",
            ));
        };
        if self.pending.locked(user.id, now) {
            return Err(DomainError::RateLimited);
        }
        if !self.accepts(user.id, code, now).await? {
            self.pending.record_failure(user.id, now);
            return Err(DomainError::invalid("two_factor_wrong_code", "the code is wrong"));
        }
        self.pending.finish(challenge, user.id);
        start_session(&*self.sessions, &*self.clock, &*self.tokens, user, reach).await
    }

    async fn accepts(
        &self,
        user_id: i64,
        code: &str,
        now: std::time::SystemTime,
    ) -> Result<bool, DomainError> {
        let Some(record) = self.store.record(user_id).await?.filter(|r| r.enabled) else {
            return Ok(false);
        };
        let digits: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        if digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_digit()) {
            return match self.codes.matching_step(&record.secret, &digits, now)? {
                Some(step) => self.store.accept_step(user_id, step).await,
                None => Ok(false),
            };
        }
        let hash = self.codes.recovery_hash(code);
        self.store.use_recovery_code(user_id, &hash).await
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::two_factor::fakes::{GOOD_CODE, TwoFactorFakes};

    #[tokio::test]
    async fn a_right_code_opens_a_session_once() {
        let f = TwoFactorFakes::enabled().await;
        let challenge = f.challenge().await;
        let signed_in = f
            .finish()
            .execute(&challenge, "123 456", SessionReach::Home)
            .await
            .unwrap();
        assert_eq!(signed_in.user.id, 1);
        let again = f
            .finish()
            .execute(&challenge, GOOD_CODE, SessionReach::Home)
            .await
            .unwrap_err();
        assert_eq!(again.code(), Some("two_factor_challenge_expired"));
    }

    #[tokio::test]
    async fn a_code_is_not_accepted_twice() {
        let f = TwoFactorFakes::enabled().await;
        let first = f.challenge().await;
        f.finish()
            .execute(&first, GOOD_CODE, SessionReach::Home)
            .await
            .unwrap();
        let second = f.challenge().await;
        let err = f
            .finish()
            .execute(&second, GOOD_CODE, SessionReach::Home)
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("two_factor_wrong_code"));
    }

    #[tokio::test]
    async fn a_recovery_code_works_once() {
        let f = TwoFactorFakes::enabled().await;
        let challenge = f.challenge().await;
        f.finish()
            .execute(&challenge, "CODE-3", SessionReach::Home)
            .await
            .unwrap();
        let challenge = f.challenge().await;
        let err = f
            .finish()
            .execute(&challenge, "code-3", SessionReach::Home)
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("two_factor_wrong_code"));
        assert_eq!(f.store.recovery_codes_left(1).await.unwrap(), 9);
    }

    #[tokio::test]
    async fn wrong_codes_run_out_the_challenge() {
        let f = TwoFactorFakes::enabled().await;
        let challenge = f.challenge().await;
        for _ in 0..5 {
            let err = f
                .finish()
                .execute(&challenge, "000000", SessionReach::Home)
                .await
                .unwrap_err();
            assert_eq!(err.code(), Some("two_factor_wrong_code"));
        }
        let err = f
            .finish()
            .execute(&challenge, GOOD_CODE, SessionReach::Home)
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("two_factor_challenge_expired"));
    }

    #[tokio::test]
    async fn fresh_challenges_do_not_reset_the_wrong_codes() {
        let f = TwoFactorFakes::enabled().await;
        for _ in 0..2 {
            let challenge = f.challenge().await;
            for _ in 0..5 {
                f.finish()
                    .execute(&challenge, "000000", SessionReach::Home)
                    .await
                    .unwrap_err();
            }
        }
        let challenge = f.challenge().await;
        let err = f
            .finish()
            .execute(&challenge, GOOD_CODE, SessionReach::Home)
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::RateLimited));
    }
}
