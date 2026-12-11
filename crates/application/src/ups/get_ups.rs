//! Use case: what the Energy screen shows about the UPS.

use lar_domain::DomainError;
use lar_domain::ups::{UpsDevice, UpsSettings};

use super::UpsDeps;

/// Where NUT stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NutState {
    /// NUT is not installed: the screen offers to set it up.
    Missing,
    /// NUT runs but knows no UPS (none plugged in, or not set up yet).
    NoUps,
    Ready(UpsDevice),
}

/// The UPS and its settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpsOverview {
    pub nut: NutState,
    pub settings: UpsSettings,
}

/// Use case: read the UPS and its settings.
#[derive(Debug, Clone)]
pub struct GetUps {
    deps: UpsDeps,
}

impl GetUps {
    pub fn new(deps: UpsDeps) -> Self {
        Self { deps }
    }

    pub async fn execute(&self) -> Result<UpsOverview, DomainError> {
        let nut = match self.deps.monitor.read().await {
            Ok(Some(device)) => NutState::Ready(device),
            Ok(None) => NutState::NoUps,
            Err(e) if e.code() == Some("ups_nut_missing") => NutState::Missing,
            Err(e) => return Err(e),
        };
        Ok(UpsOverview {
            nut,
            settings: self.deps.settings.get().await?,
        })
    }
}
