use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::{Clock, SessionStore, SessionToken, User};

/// Use case: find who owns a session token. Unknown or expired → `Unauthorized`.
#[derive(Clone)]
pub struct Authenticate {
    sessions: Arc<dyn SessionStore>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for Authenticate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Authenticate").finish_non_exhaustive()
    }
}

impl Authenticate {
    pub fn new(sessions: Arc<dyn SessionStore>, clock: Arc<dyn Clock>) -> Self {
        Self { sessions, clock }
    }

    pub async fn execute(&self, token: &SessionToken) -> Result<User, DomainError> {
        self.sessions
            .find_user(token, self.clock.now())
            .await?
            .ok_or(DomainError::Unauthorized)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::auth::fakes::Fakes;

    #[tokio::test]
    async fn valid_session_returns_its_user() {
        let f = Fakes::with_user("lucas", "secret-pass").await;
        let token = f.session_for_first_user().await;
        let user = f.authenticate().execute(&token).await.unwrap();
        assert_eq!(user.username.as_str(), "lucas");
    }

    #[tokio::test]
    async fn expired_session_is_rejected() {
        let f = Fakes::with_user("lucas", "secret-pass").await;
        let token = f.session_for_first_user().await;
        f.clock
            .advance(lar_domain::auth::SESSION_TTL + Duration::from_secs(1));
        let err = f.authenticate().execute(&token).await.unwrap_err();
        assert!(matches!(err, DomainError::Unauthorized));
    }

    #[tokio::test]
    async fn unknown_token_is_rejected() {
        let f = Fakes::default();
        let token = SessionToken::from_bytes([9; 32]);
        let err = f.authenticate().execute(&token).await.unwrap_err();
        assert!(matches!(err, DomainError::Unauthorized));
    }
}
