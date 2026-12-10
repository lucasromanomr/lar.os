//! One turn at a time for the use cases that change the tunnel.

use std::sync::Arc;

use futures_util::lock::{Mutex, MutexGuard};

/// Shared by set, remove and restore: each holds it from reading the token
/// until the connector, the saved token and the gateway's trust agree. So a
/// restore still pulling the image cannot start the old token after a remove
/// returned, and a set and a remove never interleave. Cloning shares the
/// lock; the composition root builds one and hands out clones.
#[derive(Debug, Clone, Default)]
pub struct TunnelLock(Arc<Mutex<()>>);

impl TunnelLock {
    /// Waits for the other tunnel changes to finish.
    pub(super) async fn acquire(&self) -> MutexGuard<'_, ()> {
        self.0.lock().await
    }
}
