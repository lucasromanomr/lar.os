//! One turn at a time for the use cases that publish or unpublish apps.

use std::sync::Arc;

use futures_util::lock::{Mutex, MutexGuard};

/// Shared by create, delete and restore: each holds it from its first read
/// until Tailscale, the listeners and the store all agree, so a delete can
/// never run between a create's insert and its `tailscale serve`. Cloning
/// shares the lock; the composition root builds one and hands out clones.
#[derive(Debug, Clone, Default)]
pub struct ExposureLock(Arc<Mutex<()>>);

impl ExposureLock {
    /// Waits for the other lifecycle operations to finish.
    pub(super) async fn acquire(&self) -> MutexGuard<'_, ()> {
        self.0.lock().await
    }
}
