use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{FileIndexStore, IndexControl};

/// Use case: turn the file index on or off. Off forgets every item (searches walk the disk
/// again); on starts a pass at once. Also "Update now", which only asks for a pass.
#[derive(Clone)]
pub struct SetFileIndex {
    store: Arc<dyn FileIndexStore>,
    control: Arc<dyn IndexControl>,
}

impl std::fmt::Debug for SetFileIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetFileIndex").finish_non_exhaustive()
    }
}

impl SetFileIndex {
    pub fn new(store: Arc<dyn FileIndexStore>, control: Arc<dyn IndexControl>) -> Self {
        Self { store, control }
    }

    /// Stores the choice and wakes the pass, which starts or stops on it.
    pub async fn set_enabled(&self, enabled: bool) -> Result<(), DomainError> {
        self.store.set_enabled(enabled).await?;
        self.control.request_pass();
        Ok(())
    }

    /// Asks for a pass now; refused while the index is off.
    pub async fn refresh(&self) -> Result<(), DomainError> {
        if !self.store.settings().await?.enabled {
            return Err(DomainError::conflict("file_index_off", "the file index is off"));
        }
        self.control.request_pass();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;
    use crate::files::fake_index::{FakeControl, MemoryIndex};

    #[tokio::test]
    async fn turning_off_forgets_items_and_refresh_needs_it_on() {
        let store = Arc::new(MemoryIndex::new(true, true));
        let control = Arc::new(FakeControl::default());
        let set = SetFileIndex::new(store.clone(), control.clone());
        set.refresh().await.unwrap();
        set.set_enabled(false).await.unwrap();
        let settings = store.settings().await.unwrap();
        assert!(!settings.enabled && !settings.ready);
        assert_eq!(control.requests.load(Ordering::SeqCst), 2);
        assert!(set.refresh().await.is_err());
    }
}
