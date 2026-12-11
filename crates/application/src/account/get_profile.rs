use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::account::{AccountStore, Profile};

/// Use case: the profile of the signed-in user.
#[derive(Clone)]
pub struct GetProfile {
    store: Arc<dyn AccountStore>,
}

impl std::fmt::Debug for GetProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetProfile").finish_non_exhaustive()
    }
}

impl GetProfile {
    pub fn new(store: Arc<dyn AccountStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, user_id: i64) -> Result<Profile, DomainError> {
        self.store.profile(user_id).await
    }
}
