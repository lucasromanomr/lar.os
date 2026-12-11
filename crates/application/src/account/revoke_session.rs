use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::account::SessionDirectory;

/// Use case: end one of one's own sessions (signs that browser out).
#[derive(Clone)]
pub struct RevokeSession {
    sessions: Arc<dyn SessionDirectory>,
}

impl std::fmt::Debug for RevokeSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RevokeSession").finish_non_exhaustive()
    }
}

impl RevokeSession {
    pub fn new(sessions: Arc<dyn SessionDirectory>) -> Self {
        Self { sessions }
    }

    /// `NotFound` for an unknown id or another user's session, so ids reveal nothing.
    pub async fn execute(&self, user_id: i64, session_id: i64) -> Result<(), DomainError> {
        self.sessions.revoke(user_id, session_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::fakes::AccountFakes;

    #[tokio::test]
    async fn ends_only_own_sessions() {
        let f = AccountFakes::default();
        let theirs = f.open_session(2, 7);
        let revoke = RevokeSession::new(f.sessions.clone());
        let err = revoke.execute(1, 7).await.unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)));
        assert!(f.sessions.is_open(&theirs));
        revoke.execute(2, 7).await.unwrap();
        assert!(!f.sessions.is_open(&theirs));
    }
}
