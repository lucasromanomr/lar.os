use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::approvals::{Approval, ApprovalStore};
use lar_domain::auth::Clock;

/// How many requests the list shows.
const SHOWN: usize = 50;

/// Use case: one's latest requests for approval, newest first, with their status now.
#[derive(Clone)]
pub struct ListApprovals {
    store: Arc<dyn ApprovalStore>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for ListApprovals {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListApprovals").finish_non_exhaustive()
    }
}

impl ListApprovals {
    pub fn new(store: Arc<dyn ApprovalStore>, clock: Arc<dyn Clock>) -> Self {
        Self { store, clock }
    }

    pub async fn execute(&self, user_id: i64) -> Result<Vec<Approval>, DomainError> {
        let now = self.clock.now();
        let mut list = self.store.list(user_id, SHOWN).await?;
        for approval in &mut list {
            approval.status = approval.status_at(now);
        }
        Ok(list)
    }
}
