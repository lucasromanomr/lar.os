//! The pass's controls: a wake-up for the background pass and what it is doing now.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use lar_domain::files::{IndexActivity, IndexControl};
use tokio::sync::Notify;

/// Shared by the background pass (which waits on it and reports) and the use cases (which
/// wake it). Cloning shares the same signals.
#[derive(Debug, Clone, Default)]
pub struct IndexSignals {
    wake: Arc<Notify>,
    activity: Arc<AtomicU8>,
}

impl IndexSignals {
    /// Waits for [`IndexControl::request_pass`]; a request made while nobody waits is kept.
    pub async fn requested(&self) {
        self.wake.notified().await;
    }

    /// Reports what the pass is doing.
    pub fn set_activity(&self, activity: IndexActivity) {
        let raw = match activity {
            IndexActivity::Idle => 0,
            IndexActivity::Scanning => 1,
            IndexActivity::Paused => 2,
        };
        self.activity.store(raw, Ordering::Relaxed);
    }
}

impl IndexControl for IndexSignals {
    fn request_pass(&self) {
        self.wake.notify_one();
    }

    fn activity(&self) -> IndexActivity {
        match self.activity.load(Ordering::Relaxed) {
            1 => IndexActivity::Scanning,
            2 => IndexActivity::Paused,
            _ => IndexActivity::Idle,
        }
    }
}
