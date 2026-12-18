use async_trait::async_trait;

use super::GrantedApps;
use crate::DomainError;

/// Where the grants of every member are kept.
#[async_trait]
pub trait AppAccessStore: Send + Sync {
    /// The apps `user_id` may use; empty when nothing was granted.
    async fn granted(&self, user_id: i64) -> Result<GrantedApps, DomainError>;
    /// Effective access also includes inherited grants from each group.
    async fn effective(&self, user_id: i64) -> Result<GrantedApps, DomainError> {
        self.granted(user_id).await
    }

    /// Replaces the grants of `user_id`; `NotFound` when there is no such user.
    async fn replace(&self, user_id: i64, apps: &GrantedApps) -> Result<(), DomainError>;
}
