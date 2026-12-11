//! Use case: change what happens when the power fails.

use lar_domain::DomainError;
use lar_domain::ups::UpsSettings;

use super::UpsDeps;

/// Use case: validate and save the UPS settings.
#[derive(Debug, Clone)]
pub struct UpdateUpsSettings {
    deps: UpsDeps,
}

impl UpdateUpsSettings {
    pub fn new(deps: UpsDeps) -> Self {
        Self { deps }
    }

    pub async fn execute(&self, shutdown: bool, shutdown_at: u8) -> Result<UpsSettings, DomainError> {
        let settings = UpsSettings::new(shutdown, shutdown_at)?;
        self.deps.settings.save(settings).await?;
        Ok(settings)
    }
}
