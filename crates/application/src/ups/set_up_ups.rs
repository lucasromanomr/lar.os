//! Use case: install and configure NUT for the UPS plugged in over USB.

use lar_domain::DomainError;

use super::{GetUps, UpsDeps, UpsOverview};

/// Use case: set NUT up, then read the UPS it found.
#[derive(Debug, Clone)]
pub struct SetUpUps {
    deps: UpsDeps,
}

impl SetUpUps {
    pub fn new(deps: UpsDeps) -> Self {
        Self { deps }
    }

    pub async fn execute(&self) -> Result<UpsOverview, DomainError> {
        let name = self.deps.setup.configure().await?;
        tracing::info!(ups = %name, "NUT set up for the UPS");
        GetUps::new(self.deps.clone()).execute().await
    }
}
