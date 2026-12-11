use async_trait::async_trait;

use super::{FolderGrant, NewFolderGrant};
use crate::DomainError;

/// Where the folders shared with each member are kept.
#[async_trait]
pub trait FolderGrantStore: Send + Sync {
    /// The folders shared with `user_id`, by path.
    async fn list(&self, user_id: i64) -> Result<Vec<FolderGrant>, DomainError>;
    /// One of them; `None` when `id` is not shared with `user_id`.
    async fn find(&self, user_id: i64, id: i64) -> Result<Option<FolderGrant>, DomainError>;
    /// Replaces the folders of `user_id`; `NotFound` when there is no such user.
    async fn replace(&self, user_id: i64, grants: &[NewFolderGrant]) -> Result<(), DomainError>;
}
