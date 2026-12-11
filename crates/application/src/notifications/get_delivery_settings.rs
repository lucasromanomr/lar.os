use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::notifications::{DeliverySettings, DeliverySettingsStore};

/// Use case: the mail server and quiet hours. The API never shows the password.
#[derive(Clone)]
pub struct GetDeliverySettings {
    store: Arc<dyn DeliverySettingsStore>,
}

impl std::fmt::Debug for GetDeliverySettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetDeliverySettings").finish_non_exhaustive()
    }
}

impl GetDeliverySettings {
    pub fn new(store: Arc<dyn DeliverySettingsStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self) -> Result<DeliverySettings, DomainError> {
        self.store.load().await
    }
}
