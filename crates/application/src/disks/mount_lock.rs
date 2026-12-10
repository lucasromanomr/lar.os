use std::sync::Arc;

use futures_util::lock::{Mutex, MutexGuard};

/// One lock shared by mounting and unmounting, so two requests never act on
/// the mount table at the same time. Async, because it is held while `mount`
/// runs; nothing else ever waits on it.
#[derive(Debug, Clone, Default)]
pub struct MountLock(Arc<Mutex<()>>);

impl MountLock {
    pub(super) async fn acquire(&self) -> MutexGuard<'_, ()> {
        self.0.lock().await
    }
}
