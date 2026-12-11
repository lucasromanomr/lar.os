//! Tailscale adapter: drives the official `tailscale` client by process.

mod command;
mod lan_routes;
mod prefs_json;
mod serve_json;
mod sqlite_exposure_store;
mod sqlite_settings_store;
mod status_json;
mod tailscale_cli;

pub use sqlite_exposure_store::SqliteExposureStore;
pub use sqlite_settings_store::SqliteTailscaleSettingsStore;
pub use tailscale_cli::TailscaleCli;
