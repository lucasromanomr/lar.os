//! Tailscale: reach LarOS from the owner's tailnet without opening a router port,
//! with HTTPS on the machine's `*.ts.net` name. LarOS drives the official client.

mod auth_key;
mod device_name;
mod exposure;
mod exposure_listeners;
mod exposure_store;
mod settings_store;
mod status;
mod tailscale_client;
mod up_options;

pub use auth_key::AuthKey;
pub use device_name::DeviceName;
pub use exposure::{Exposure, ExposureMode, ExposurePort, ServedPort};
pub use exposure_listeners::ExposureListeners;
pub use exposure_store::ExposureStore;
pub use settings_store::TailscaleSettingsStore;
pub use status::{TailscalePeer, TailscaleState, TailscaleStatus};
pub use tailscale_client::TailscaleClient;
pub use up_options::UpOptions;
