use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::notifications::{Channel, ChannelPatch, ChannelStore};

/// Use case: rename a channel, change its level or turn it on or off.
#[derive(Clone)]
pub struct UpdateChannel {
    store: Arc<dyn ChannelStore>,
}

impl std::fmt::Debug for UpdateChannel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateChannel").finish_non_exhaustive()
    }
}

impl UpdateChannel {
    pub fn new(store: Arc<dyn ChannelStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, id: i64, patch: ChannelPatch) -> Result<Channel, DomainError> {
        self.store.update(id, &patch).await
    }
}
