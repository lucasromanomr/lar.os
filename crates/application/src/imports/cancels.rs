use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use lar_domain::imports::{CancelSignal, ImportJobId};

/// The cancel signal of every job not finished yet. Shared by the HTTP side
/// (cancel) and the worker (checks it, cancels all at shutdown).
#[derive(Debug, Clone, Default)]
pub struct ImportCancels(Arc<Mutex<HashMap<ImportJobId, CancelSignal>>>);

impl ImportCancels {
    /// The signal of `id`, created on first use.
    pub fn signal(&self, id: ImportJobId) -> CancelSignal {
        self.lock().entry(id).or_default().clone()
    }

    /// Cancels `id` if it is tracked; `false` when it is not (finished or unknown).
    pub fn cancel(&self, id: ImportJobId) -> bool {
        self.lock().get(&id).map(CancelSignal::cancel).is_some()
    }

    /// Cancels every tracked job (server shutdown).
    pub fn cancel_all(&self) {
        self.lock().values().for_each(CancelSignal::cancel);
    }

    /// Stops tracking a finished job.
    pub fn remove(&self, id: ImportJobId) {
        self.lock().remove(&id);
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<ImportJobId, CancelSignal>> {
        // Every update is a single map operation, so a poisoned map is consistent.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancels_tracked_jobs_only() {
        let c = ImportCancels::default();
        let s = c.signal(1);
        assert!(!c.cancel(2));
        assert!(c.cancel(1) && s.is_cancelled());
        let t = c.signal(3);
        c.cancel_all();
        assert!(t.is_cancelled());
        c.remove(3);
        assert!(!c.cancel(3));
    }
}
