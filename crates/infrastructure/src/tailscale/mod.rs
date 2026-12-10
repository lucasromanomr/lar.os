//! Tailscale adapter: drives the official `tailscale` client by process.

mod command;
mod lan_routes;
mod serve_json;
mod sqlite_exposure_store;
mod status_json;
mod tailscale_cli;

pub use sqlite_exposure_store::SqliteExposureStore;
pub use tailscale_cli::TailscaleCli;
