use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::docker_space::{AutoClean, AutoCleanStore};

/// Use case: turn the weekly cleanup of unused images on or off.
#[derive(Clone)]
pub struct SetAutoClean {
    store: Arc<dyn AutoCleanStore>,
}

impl std::fmt::Debug for SetAutoClean {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetAutoClean").finish_non_exhaustive()
    }
}

impl SetAutoClean {
    pub fn new(store: Arc<dyn AutoCleanStore>) -> Self {
        Self { store }
    }

    /// Saves the switch and answers the new state.
    pub async fn execute(&self, enabled: bool) -> Result<AutoClean, DomainError> {
        self.store.set_enabled(enabled).await?;
        tracing::info!(enabled, "weekly docker cleanup switched");
        self.store.get().await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::MemoryAutoClean;
    use super::*;

    #[tokio::test]
    async fn switches_on_and_off() {
        let store = Arc::new(MemoryAutoClean::default());
        let set = SetAutoClean::new(store.clone());
        assert!(set.execute(true).await.unwrap().enabled);
        assert!(!set.execute(false).await.unwrap().enabled);
    }
}
