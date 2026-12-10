use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::power::{EnergySettings, EnergySettingsStore};

/// Use case: read the tariff, currency and estimate watts.
#[derive(Clone)]
pub struct GetEnergySettings {
    store: Arc<dyn EnergySettingsStore>,
}

impl std::fmt::Debug for GetEnergySettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetEnergySettings").finish_non_exhaustive()
    }
}

impl GetEnergySettings {
    pub fn new(store: Arc<dyn EnergySettingsStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self) -> Result<EnergySettings, DomainError> {
        self.store.load().await
    }
}
