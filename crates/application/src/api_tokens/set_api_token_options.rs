use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::api_tokens::{ApiToken, ApiTokenOptions, ApiTokenStore};

/// Use case: turn simulation or "ask before every change" on or off for one's own token.
#[derive(Clone)]
pub struct SetApiTokenOptions {
    store: Arc<dyn ApiTokenStore>,
}

impl std::fmt::Debug for SetApiTokenOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetApiTokenOptions").finish_non_exhaustive()
    }
}

impl SetApiTokenOptions {
    pub fn new(store: Arc<dyn ApiTokenStore>) -> Self {
        Self { store }
    }

    /// `NotFound` for an unknown id or someone else's token.
    pub async fn execute(
        &self,
        user_id: i64,
        id: i64,
        options: ApiTokenOptions,
    ) -> Result<ApiToken, DomainError> {
        self.store.set_options(user_id, id, options).await
    }
}
