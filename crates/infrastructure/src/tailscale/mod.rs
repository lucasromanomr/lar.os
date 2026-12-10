//! Tailscale adapter: drives the official `tailscale` client by process.

mod command;
mod lan_routes;
mod status_json;
mod tailscale_cli;

pub use tailscale_cli::TailscaleCli;
