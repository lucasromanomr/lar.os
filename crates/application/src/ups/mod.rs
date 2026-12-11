//! UPS use cases: the screen, its settings, the NUT setup and the watch that warns and shuts down.

mod check_ups;
#[cfg(test)]
mod fakes;
mod get_ups;
mod set_up_ups;
mod update_ups_settings;

use std::sync::Arc;

use lar_domain::notifications::Notifier;
use lar_domain::ups::{UpsMonitor, UpsSettingsStore, UpsSetup};

pub use check_ups::CheckUps;
pub use get_ups::{GetUps, NutState, UpsOverview};
pub use set_up_ups::SetUpUps;
pub use update_ups_settings::UpdateUpsSettings;

/// The ports the UPS use cases share.
#[derive(Clone)]
pub struct UpsDeps {
    pub monitor: Arc<dyn UpsMonitor>,
    pub setup: Arc<dyn UpsSetup>,
    pub settings: Arc<dyn UpsSettingsStore>,
    pub notifier: Arc<dyn Notifier>,
}

impl std::fmt::Debug for UpsDeps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpsDeps").finish_non_exhaustive()
    }
}
