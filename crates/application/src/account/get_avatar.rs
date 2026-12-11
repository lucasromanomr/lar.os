use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::account::{AccountStore, Avatar};

/// Use case: the avatar image of a user; `NotFound` without one.
#[derive(Clone)]
pub struct GetAvatar {
    store: Arc<dyn AccountStore>,
}

impl std::fmt::Debug for GetAvatar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetAvatar").finish_non_exhaustive()
    }
}

impl GetAvatar {
    pub fn new(store: Arc<dyn AccountStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, user_id: i64) -> Result<Avatar, DomainError> {
        self.store
            .avatar(user_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("avatar".into()))
    }
}
