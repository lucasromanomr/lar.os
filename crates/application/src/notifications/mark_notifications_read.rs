use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::notifications::NotificationStore;

/// Use case: mark one notification, or all of them, as read.
#[derive(Clone)]
pub struct MarkNotificationsRead {
    store: Arc<dyn NotificationStore>,
}

impl std::fmt::Debug for MarkNotificationsRead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MarkNotificationsRead").finish_non_exhaustive()
    }
}

impl MarkNotificationsRead {
    pub fn new(store: Arc<dyn NotificationStore>) -> Self {
        Self { store }
    }

    /// `Some(id)` marks that one (`NotFound` if gone); `None` marks all.
    pub async fn execute(&self, id: Option<i64>) -> Result<(), DomainError> {
        match id {
            Some(id) => self.store.mark_read(id).await,
            None => self.store.mark_all_read().await,
        }
    }
}
