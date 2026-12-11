//! UPS (no-break): read the battery through NUT, warn when the power fails and shut the server
//! down cleanly before the battery runs out.

mod ports;
mod reading;
mod settings;
mod watch;

pub use ports::{UpsMonitor, UpsSettingsStore, UpsSetup};
pub use reading::{UpsDevice, UpsReading};
pub use settings::UpsSettings;
pub use watch::{UpsEvent, UpsWatch};
