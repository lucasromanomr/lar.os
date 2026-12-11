use std::time::SystemTime;

use async_trait::async_trait;

use super::{NewNotification, Notification};
use crate::DomainError;

/// Most notifications kept; older ones are dropped when a new one arrives.
pub const KEEP_AT_MOST: u32 = 500;

/// Port: the notifications the center lists.
#[async_trait]
pub trait NotificationStore: Send + Sync {
    /// Stores `n` as unread and drops the oldest beyond [`KEEP_AT_MOST`].
    async fn add(&self, n: &NewNotification, at: SystemTime) -> Result<Notification, DomainError>;
    /// The newest `limit` notifications, newest first.
    async fn list(&self, limit: u32) -> Result<Vec<Notification>, DomainError>;
    /// How many are unread.
    async fn unread(&self) -> Result<u32, DomainError>;
    /// Marks one as read. `NotFound` when there is no such notification.
    async fn mark_read(&self, id: i64) -> Result<(), DomainError>;
    /// Marks every notification as read.
    async fn mark_all_read(&self) -> Result<(), DomainError>;
    /// Deletes one. `NotFound` when there is no such notification.
    async fn remove(&self, id: i64) -> Result<(), DomainError>;
    /// Deletes every notification.
    async fn clear(&self) -> Result<(), DomainError>;
}
