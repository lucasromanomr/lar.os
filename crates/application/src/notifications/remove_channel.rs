use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::notifications::ChannelStore;

/// Use case: forget a channel and its secret.
#[derive(Clone)]
pub struct RemoveChannel {
    store: Arc<dyn ChannelStore>,
}

impl std::fmt::Debug for RemoveChannel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoveChannel").finish_non_exhaustive()
    }
}

impl RemoveChannel {
    pub fn new(store: Arc<dyn ChannelStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, id: i64) -> Result<(), DomainError> {
        self.store.remove(id).await
    }
}
