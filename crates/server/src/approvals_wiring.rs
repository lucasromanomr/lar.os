//! The approvals feature's state: a token's sensitive changes wait for its owner.

use std::sync::Arc;

use lar_api::approvals::ApprovalsState;
use lar_application::approvals::{DecideApproval, HoldAction, ListApprovals, UseApproval};
use lar_domain::auth::Clock;
use lar_domain::notifications::Notifier;
use lar_infrastructure::SqlitePool;
use lar_infrastructure::approvals::SqliteApprovalStore;

/// Builds the use cases over the database; new requests reach the notification center.
pub fn build(db: SqlitePool, clock: Arc<dyn Clock>, notifier: Arc<dyn Notifier>) -> ApprovalsState {
    let store = Arc::new(SqliteApprovalStore::new(db));
    ApprovalsState {
        hold: HoldAction::new(store.clone(), clock.clone()).with_notifier(notifier),
        use_approval: UseApproval::new(store.clone(), clock.clone()),
        list: ListApprovals::new(store.clone(), clock.clone()),
        decide: DecideApproval::new(store, clock),
    }
}
