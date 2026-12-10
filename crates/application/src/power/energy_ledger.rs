use std::sync::Arc;
use std::time::SystemTime;

use futures_util::lock::{Mutex, MutexGuard};
use lar_domain::power::{EnergyAccumulator, PowerReading};

/// In-memory energy state shared by the sampler and the readers.
///
/// One async lock covers the open hour, the hours waiting to be written and
/// the database write itself, so a reader sees every hour exactly once:
/// either still in memory or already stored, never both or neither.
#[derive(Clone, Default)]
pub struct EnergyLedger {
    inner: Arc<Mutex<LedgerState>>,
}

impl std::fmt::Debug for EnergyLedger {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EnergyLedger").finish_non_exhaustive()
    }
}

/// What the ledger holds.
#[derive(Debug, Default)]
pub(super) struct LedgerState {
    pub acc: EnergyAccumulator,
    /// The newest reading, for `GET /now`.
    pub latest: Option<PowerReading>,
    /// When the previous sample was taken, to know how long its draw lasted.
    pub last_sample: Option<SystemTime>,
}

impl EnergyLedger {
    /// Async lock: may be held across a database write, never blocks a thread.
    pub(super) async fn lock(&self) -> MutexGuard<'_, LedgerState> {
        self.inner.lock().await
    }
}
