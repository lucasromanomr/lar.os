use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::approvals::{ApprovalStore, HeldAction, UseOutcome};
use lar_domain::auth::Clock;

/// Use case: a token comes back with an approval id; it goes ahead only if that id was
/// allowed for this very token and request, in time, and was not used before.
#[derive(Clone)]
pub struct UseApproval {
    store: Arc<dyn ApprovalStore>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for UseApproval {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UseApproval").finish_non_exhaustive()
    }
}

impl UseApproval {
    pub fn new(store: Arc<dyn ApprovalStore>, clock: Arc<dyn Clock>) -> Self {
        Self { store, clock }
    }

    pub async fn execute(
        &self,
        id: i64,
        token_id: i64,
        action: &HeldAction,
    ) -> Result<UseOutcome, DomainError> {
        self.store
            .use_approval(id, token_id, action, self.clock.now())
            .await
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use lar_domain::approvals::APPROVAL_WINDOW;

    use super::*;
    use crate::approvals::fakes::MemoryApprovals;
    use crate::approvals::{DecideApproval, HoldAction};
    use crate::auth::fakes::FakeClock;

    #[tokio::test]
    async fn an_approval_fits_one_request_once_and_in_time() {
        let store = Arc::new(MemoryApprovals::default());
        let clock = Arc::new(FakeClock::default());
        let hold = HoldAction::new(store.clone(), clock.clone());
        let decide = DecideApproval::new(store.clone(), clock.clone());
        let use_it = UseApproval::new(store, clock.clone());
        let action = HeldAction::new("POST", "/api/v1/power/restart", b"");
        let held = hold.execute(1, 7, &action).await.unwrap();
        assert_eq!(
            use_it.execute(held.id, 7, &action).await.unwrap(),
            UseOutcome::Pending
        );
        decide.execute(1, held.id, true).await.unwrap();
        let other = HeldAction::new("POST", "/api/v1/power/shutdown", b"");
        assert_eq!(
            use_it.execute(held.id, 7, &other).await.unwrap(),
            UseOutcome::Invalid
        );
        assert_eq!(
            use_it.execute(held.id, 8, &action).await.unwrap(),
            UseOutcome::Invalid
        );
        assert_eq!(use_it.execute(held.id, 7, &action).await.unwrap(), UseOutcome::Go);
        assert_eq!(
            use_it.execute(held.id, 7, &action).await.unwrap(),
            UseOutcome::Invalid
        );
        let late = hold.execute(1, 7, &other).await.unwrap();
        decide.execute(1, late.id, true).await.unwrap();
        clock.advance(APPROVAL_WINDOW + Duration::from_secs(1));
        assert_eq!(
            use_it.execute(late.id, 7, &other).await.unwrap(),
            UseOutcome::Invalid
        );
    }
}
