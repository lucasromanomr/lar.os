use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::notifications::NotificationStore;

/// Use case: delete one notification, or clear the center.
#[derive(Clone)]
pub struct RemoveNotifications {
    store: Arc<dyn NotificationStore>,
}

impl std::fmt::Debug for RemoveNotifications {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoveNotifications").finish_non_exhaustive()
    }
}

impl RemoveNotifications {
    pub fn new(store: Arc<dyn NotificationStore>) -> Self {
        Self { store }
    }

    /// `Some(id)` deletes that one (`NotFound` if gone); `None` deletes all.
    pub async fn execute(&self, id: Option<i64>) -> Result<(), DomainError> {
        match id {
            Some(id) => self.store.remove(id).await,
            None => self.store.clear().await,
        }
    }
}
