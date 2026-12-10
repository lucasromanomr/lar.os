use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::{SessionToken, User, UserRepository};

use super::Authenticate;

/// What the sign-in screen needs to know before showing anything.
#[derive(Debug, Clone)]
pub struct AuthStatus {
    /// No account exists yet: the first visitor creates the administrator.
    pub setup_required: bool,
    /// The signed-in user, if the browser holds a valid session.
    pub user: Option<User>,
}

/// Use case: tell the web UI whether to show setup, sign-in or the desktop.
#[derive(Clone)]
pub struct GetAuthStatus {
    users: Arc<dyn UserRepository>,
    authenticate: Authenticate,
}

impl std::fmt::Debug for GetAuthStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetAuthStatus").finish_non_exhaustive()
    }
}

impl GetAuthStatus {
    pub fn new(users: Arc<dyn UserRepository>, authenticate: Authenticate) -> Self {
        Self { users, authenticate }
    }

    pub async fn execute(&self, token: Option<&SessionToken>) -> Result<AuthStatus, DomainError> {
        let setup_required = !self.users.any_exists().await?;
        let user = match token {
            None => None,
            Some(token) => match self.authenticate.execute(token).await {
                Ok(user) => Some(user),
                Err(DomainError::Unauthorized) => None,
                Err(e) => return Err(e),
            },
        };
        Ok(AuthStatus { setup_required, user })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::fakes::Fakes;

    #[tokio::test]
    async fn empty_server_requires_setup() {
        let f = Fakes::default();
        let status = f.status().execute(None).await.unwrap();
        assert!(status.setup_required);
        assert!(status.user.is_none());
    }

    #[tokio::test]
    async fn valid_token_shows_the_user() {
        let f = Fakes::with_user("lucas", "secret-pass").await;
        let token = f.session_for_first_user().await;
        let status = f.status().execute(Some(&token)).await.unwrap();
        assert!(!status.setup_required);
        assert_eq!(status.user.unwrap().username.as_str(), "lucas");
    }

    #[tokio::test]
    async fn bad_token_is_just_signed_out() {
        let f = Fakes::with_user("lucas", "secret-pass").await;
        let token = SessionToken::from_bytes([7; 32]);
        let status = f.status().execute(Some(&token)).await.unwrap();
        assert!(status.user.is_none());
    }
}
