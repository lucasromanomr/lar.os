use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Password, PasswordHasher, SessionReach, SessionStore, TokenSource, UserRepository, Username,
};

use super::{SignedIn, start_session};

/// Use case: on first run, create the administrator account and sign them in.
#[derive(Clone)]
pub struct SetupAdmin {
    users: Arc<dyn UserRepository>,
    hasher: Arc<dyn PasswordHasher>,
    sessions: Arc<dyn SessionStore>,
    clock: Arc<dyn Clock>,
    tokens: Arc<dyn TokenSource>,
}

impl std::fmt::Debug for SetupAdmin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetupAdmin").finish_non_exhaustive()
    }
}

impl SetupAdmin {
    pub fn new(
        users: Arc<dyn UserRepository>,
        hasher: Arc<dyn PasswordHasher>,
        sessions: Arc<dyn SessionStore>,
        clock: Arc<dyn Clock>,
        tokens: Arc<dyn TokenSource>,
    ) -> Self {
        Self {
            users,
            hasher,
            sessions,
            clock,
            tokens,
        }
    }

    pub async fn execute(&self, username: &str, password: &str) -> Result<SignedIn, DomainError> {
        if self.users.any_exists().await? {
            return Err(already_set_up());
        }
        let username = Username::parse(username)?;
        let password = Password::parse(password)?;
        let hash = self.hasher.hash(&password).await?;
        // The repository re-checks atomically, so a racing second setup still gets Conflict.
        let user = self.users.create_first(&username, &hash).await?;
        // Setup is refused on the public address.
        start_session(
            &*self.sessions,
            &*self.clock,
            &*self.tokens,
            user,
            SessionReach::Home,
        )
        .await
    }
}

fn already_set_up() -> DomainError {
    DomainError::Conflict("the server is already set up".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::fakes::Fakes;

    #[tokio::test]
    async fn creates_the_admin_and_a_session() {
        let f = Fakes::default();
        let signed_in = f.setup().execute("Lucas", "secret-pass").await.unwrap();
        assert_eq!(signed_in.user.username.as_str(), "lucas");
        let user = f.authenticate().execute(&signed_in.token).await.unwrap();
        assert_eq!(user, signed_in.user);
    }

    #[tokio::test]
    async fn only_works_once() {
        let f = Fakes::default();
        f.setup().execute("lucas", "secret-pass").await.unwrap();
        let err = f.setup().execute("other", "secret-pass").await.unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)));
    }

    #[tokio::test]
    async fn rejects_bad_input() {
        let f = Fakes::default();
        let err = f.setup().execute("lucas", "short").await.unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)));
        let err = f.setup().execute("x", "secret-pass").await.unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)));
    }
}
