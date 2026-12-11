use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::api_tokens::{ApiToken, ApiTokenStore};

/// Use case: one's own tokens, newest first, expired ones included so they can be cleaned up.
#[derive(Clone)]
pub struct ListApiTokens {
    store: Arc<dyn ApiTokenStore>,
}

impl std::fmt::Debug for ListApiTokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListApiTokens").finish_non_exhaustive()
    }
}

impl ListApiTokens {
    pub fn new(store: Arc<dyn ApiTokenStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, user_id: i64) -> Result<Vec<ApiToken>, DomainError> {
        self.store.list(user_id).await
    }
}
