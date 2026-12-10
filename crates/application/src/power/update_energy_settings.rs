use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::power::{EnergySettings, EnergySettingsStore};

/// Use case: replace the tariff, currency and estimate watts. The values are
/// already checked by `EnergySettings::new`; the next sample uses them.
#[derive(Clone)]
pub struct UpdateEnergySettings {
    store: Arc<dyn EnergySettingsStore>,
}

impl std::fmt::Debug for UpdateEnergySettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateEnergySettings").finish_non_exhaustive()
    }
}

impl UpdateEnergySettings {
    pub fn new(store: Arc<dyn EnergySettingsStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, settings: EnergySettings) -> Result<EnergySettings, DomainError> {
        self.store.save(&settings).await?;
        Ok(settings)
    }
}
