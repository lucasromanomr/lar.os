use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::{SessionStore, SessionToken};

/// Use case: end a session. Ending one that does not exist is not an error.
#[derive(Clone)]
pub struct Logout {
    sessions: Arc<dyn SessionStore>,
}

impl std::fmt::Debug for Logout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Logout").finish_non_exhaustive()
    }
}

impl Logout {
    pub fn new(sessions: Arc<dyn SessionStore>) -> Self {
        Self { sessions }
    }

    pub async fn execute(&self, token: &SessionToken) -> Result<(), DomainError> {
        self.sessions.delete(token).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::fakes::Fakes;

    #[tokio::test]
    async fn session_stops_working() {
        let f = Fakes::with_user("lucas", "secret-pass").await;
        let token = f.session_for_first_user().await;
        Logout::new(f.sessions.clone()).execute(&token).await.unwrap();
        assert!(f.authenticate().execute(&token).await.is_err());
    }
}
