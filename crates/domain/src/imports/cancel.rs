use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A flag the worker checks between files and between chunks of a file.
/// Clones share the flag; setting it is final.
#[derive(Debug, Clone, Default)]
pub struct CancelSignal(Arc<AtomicBool>);

impl CancelSignal {
    /// Asks the job to stop at the next check.
    pub fn cancel(&self) {
        // Release/Acquire: whatever the canceller did before is seen by the worker.
        self.0.store(true, Ordering::Release);
    }

    /// Whether the job was asked to stop.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clones_share_the_flag() {
        let a = CancelSignal::default();
        let b = a.clone();
        assert!(!b.is_cancelled());
        a.cancel();
        assert!(b.is_cancelled());
    }
}
