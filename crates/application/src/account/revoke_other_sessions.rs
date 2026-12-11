use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::account::SessionDirectory;
use lar_domain::auth::SessionToken;

/// Use case: sign out everywhere else, keeping the session asking.
#[derive(Clone)]
pub struct RevokeOtherSessions {
    sessions: Arc<dyn SessionDirectory>,
}

impl std::fmt::Debug for RevokeOtherSessions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RevokeOtherSessions").finish_non_exhaustive()
    }
}

impl RevokeOtherSessions {
    pub fn new(sessions: Arc<dyn SessionDirectory>) -> Self {
        Self { sessions }
    }

    /// Answers how many sessions ended.
    pub async fn execute(&self, user_id: i64, current: &SessionToken) -> Result<u64, DomainError> {
        self.sessions.revoke_others(user_id, current).await
    }
}
