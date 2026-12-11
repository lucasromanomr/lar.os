use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::notifications::{KEEP_AT_MOST, Notification, NotificationStore};

/// The newest notifications and how many are unread.
#[derive(Debug, Clone, PartialEq)]
pub struct NotificationPage {
    pub items: Vec<Notification>,
    pub unread: u32,
}

/// Use case: what the notification center shows.
#[derive(Clone)]
pub struct ListNotifications {
    store: Arc<dyn NotificationStore>,
}

impl std::fmt::Debug for ListNotifications {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListNotifications").finish_non_exhaustive()
    }
}

impl ListNotifications {
    pub fn new(store: Arc<dyn NotificationStore>) -> Self {
        Self { store }
    }

    /// At most `limit` items (clamped to 1..=[`KEEP_AT_MOST`]), newest first.
    pub async fn execute(&self, limit: u32) -> Result<NotificationPage, DomainError> {
        let items = self.store.list(limit.clamp(1, KEEP_AT_MOST)).await?;
        let unread = self.store.unread().await?;
        Ok(NotificationPage { items, unread })
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::notifications::{Category, Level, NewNotification};

    use super::super::fakes::World;
    use super::*;

    #[tokio::test]
    async fn lists_newest_first_with_the_unread_count() {
        let w = World::new();
        for code in ["a", "b", "c"] {
            w.notify()
                .execute(NewNotification::new(Category::System, Level::Info, code, code))
                .await
                .unwrap();
        }
        w.store.mark_read(1).await.unwrap();
        let page = ListNotifications::new(w.store.clone()).execute(2).await.unwrap();
        assert_eq!(
            page.items
                .iter()
                .map(|n| n.event.code.as_str())
                .collect::<Vec<_>>(),
            ["c", "b"]
        );
        assert_eq!(page.unread, 2);
    }
}
