use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Allows one restart or shutdown in flight at a time, for the whole server.
/// Shared by the HTTP actions and the schedule, so they cannot overlap.
#[derive(Debug, Clone, Default)]
pub struct PowerActionGate {
    pending: Arc<AtomicBool>,
}

impl PowerActionGate {
    /// Takes the gate. `false` when an action is already pending.
    pub(super) fn try_take(&self) -> bool {
        // One atomic step: of two callers racing, exactly one sees `false` and wins.
        self.pending
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    /// Lets a new action through again.
    pub(super) fn release(&self) {
        self.pending.store(false, Ordering::Release);
    }

    /// Whether an action is pending right now.
    pub fn is_pending(&self) -> bool {
        self.pending.load(Ordering::Acquire)
    }
}
