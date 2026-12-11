use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::approvals::{Approval, ApprovalStore};
use lar_domain::auth::Clock;

/// Use case: the owner allows or denies one of their pending requests.
#[derive(Clone)]
pub struct DecideApproval {
    store: Arc<dyn ApprovalStore>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for DecideApproval {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DecideApproval").finish_non_exhaustive()
    }
}

impl DecideApproval {
    pub fn new(store: Arc<dyn ApprovalStore>, clock: Arc<dyn Clock>) -> Self {
        Self { store, clock }
    }

    /// `NotFound` for someone else's request, one already answered or one that expired.
    pub async fn execute(&self, user_id: i64, id: i64, allow: bool) -> Result<Approval, DomainError> {
        self.store.decide(user_id, id, allow, self.clock.now()).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::approvals::{ApprovalStatus, HeldAction};

    use super::*;
    use crate::approvals::HoldAction;
    use crate::approvals::fakes::MemoryApprovals;
    use crate::auth::fakes::FakeClock;

    #[tokio::test]
    async fn only_the_owner_answers_and_only_once() {
        let store = Arc::new(MemoryApprovals::default());
        let clock = Arc::new(FakeClock::default());
        let held = HoldAction::new(store.clone(), clock.clone())
            .execute(1, 7, &HeldAction::new("DELETE", "/api/v1/apps/x", b""))
            .await
            .unwrap();
        let decide = DecideApproval::new(store, clock);
        assert!(matches!(
            decide.execute(2, held.id, true).await,
            Err(DomainError::NotFound(_))
        ));
        assert_eq!(
            decide.execute(1, held.id, false).await.unwrap().status,
            ApprovalStatus::Denied
        );
        assert!(decide.execute(1, held.id, true).await.is_err());
    }
}
