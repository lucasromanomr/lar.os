//! One turn at a time for the use cases that change the tunnel.

use std::sync::Arc;

use futures_util::lock::{Mutex, MutexGuard};

/// Serializes tunnel changes, publications and wildcard ownership changes.
/// Clones share one lock so all mutations see a consistent saved tunnel.
#[derive(Debug, Clone, Default)]
pub struct TunnelLock(Arc<Mutex<()>>);

impl TunnelLock {
    /// Waits for the other tunnel changes to finish.
    pub(super) async fn acquire(&self) -> MutexGuard<'_, ()> {
        self.0.lock().await
    }
}
