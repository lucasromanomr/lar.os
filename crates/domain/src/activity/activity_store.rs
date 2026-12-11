use std::time::SystemTime;

use async_trait::async_trait;

use crate::DomainError;

use super::{Change, NewChange};

/// Entries kept; older ones are dropped as new ones arrive.
pub const KEEP_AT_MOST: i64 = 5000;

/// Port: where the timeline is kept.
#[async_trait]
pub trait ActivityStore: Send + Sync {
    /// Records a change at `at` and drops the oldest past `KEEP_AT_MOST`.
    async fn add(&self, change: &NewChange, at: SystemTime) -> Result<(), DomainError>;
    /// Newest first: up to `limit` entries older than `before` (an id), or the newest when `None`.
    async fn list(&self, before: Option<i64>, limit: u32) -> Result<Vec<Change>, DomainError>;
}
