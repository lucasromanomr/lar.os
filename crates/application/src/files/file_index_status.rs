use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{FileIndexStore, IndexActivity, IndexControl, IndexSettings};

/// The file index as Settings shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileIndexStatus {
    pub settings: IndexSettings,
    pub activity: IndexActivity,
    /// Files and folders stored.
    pub items: u64,
}

/// Use case: read the file index's state for Settings › Files.
#[derive(Clone)]
pub struct GetFileIndexStatus {
    store: Arc<dyn FileIndexStore>,
    control: Arc<dyn IndexControl>,
}

impl std::fmt::Debug for GetFileIndexStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetFileIndexStatus").finish_non_exhaustive()
    }
}

impl GetFileIndexStatus {
    pub fn new(store: Arc<dyn FileIndexStore>, control: Arc<dyn IndexControl>) -> Self {
        Self { store, control }
    }

    pub async fn execute(&self) -> Result<FileIndexStatus, DomainError> {
        let settings = self.store.settings().await?;
        // While off, the pass does nothing: say idle whatever it last reported.
        let activity = if settings.enabled {
            self.control.activity()
        } else {
            IndexActivity::Idle
        };
        Ok(FileIndexStatus {
            items: self.store.count().await?,
            activity,
            settings,
        })
    }
}
