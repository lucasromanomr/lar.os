use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::notifications::{Channel, ChannelStore};

/// Use case: the saved channels.
#[derive(Clone)]
pub struct ListChannels {
    store: Arc<dyn ChannelStore>,
}

impl std::fmt::Debug for ListChannels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListChannels").finish_non_exhaustive()
    }
}

impl ListChannels {
    pub fn new(store: Arc<dyn ChannelStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self) -> Result<Vec<Channel>, DomainError> {
        self.store.list().await
    }
}
