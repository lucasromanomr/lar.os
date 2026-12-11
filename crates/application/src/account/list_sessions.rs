use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::account::{SessionDirectory, SessionInfo};
use lar_domain::auth::{Clock, SessionToken};

/// Use case: the open sessions of the signed-in user, marking the one asking.
#[derive(Clone)]
pub struct ListSessions {
    sessions: Arc<dyn SessionDirectory>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for ListSessions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListSessions").finish_non_exhaustive()
    }
}

impl ListSessions {
    pub fn new(sessions: Arc<dyn SessionDirectory>, clock: Arc<dyn Clock>) -> Self {
        Self { sessions, clock }
    }

    pub async fn execute(
        &self,
        user_id: i64,
        current: &SessionToken,
    ) -> Result<Vec<SessionInfo>, DomainError> {
        self.sessions.list(user_id, current, self.clock.now()).await
    }
}
