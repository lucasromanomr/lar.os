use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::settings::{Settings, SettingsStore};

/// Use case: read every setting.
#[derive(Clone)]
pub struct GetSettings {
    store: Arc<dyn SettingsStore>,
}

impl std::fmt::Debug for GetSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetSettings").finish_non_exhaustive()
    }
}

impl GetSettings {
    pub fn new(store: Arc<dyn SettingsStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self) -> Result<Settings, DomainError> {
        self.store.load().await
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::MemorySettings;
    use super::*;

    #[tokio::test]
    async fn reads_the_store() {
        let store = Arc::new(MemorySettings::default());
        let settings = GetSettings::new(store).execute().await.unwrap();
        assert_eq!(settings, Settings::default());
    }
}
