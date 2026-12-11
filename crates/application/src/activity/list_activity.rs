use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::activity::{ActivityStore, Change};

/// Use case: a page of the timeline, newest first.
#[derive(Clone)]
pub struct ListActivity {
    store: Arc<dyn ActivityStore>,
}

impl std::fmt::Debug for ListActivity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListActivity").finish_non_exhaustive()
    }
}

impl ListActivity {
    /// Entries per page when the caller does not say.
    pub const DEFAULT_LIMIT: u32 = 100;

    pub fn new(store: Arc<dyn ActivityStore>) -> Self {
        Self { store }
    }

    /// Up to `limit` (1–500) entries older than `before`.
    pub async fn execute(&self, before: Option<i64>, limit: u32) -> Result<Vec<Change>, DomainError> {
        self.store.list(before, limit.clamp(1, 500)).await
    }
}
