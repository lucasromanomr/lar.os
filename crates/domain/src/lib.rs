//! Domain layer: what the system is, independent of how it runs.
//!
//! Rules: no I/O, no async runtime, no web or database crates. Ports (traits)
//! live next to the entities they serve; adapters implement them elsewhere.

pub mod account;
pub mod activity;
pub mod api_tokens;
pub mod app_access;
pub mod approvals;
pub mod apps;
pub mod auth;
pub mod automations;
pub mod backups;
pub mod certificates;
pub mod cloud_drives;
pub mod cloudflare;
pub mod ddns;
pub mod desktop;
pub mod disks;
pub mod docker_space;
pub mod error;
pub mod factory_reset;
pub mod file_requests;
pub mod files;
pub mod gateway;
pub mod imports;
pub mod links;
pub mod media;
pub mod migration;
pub mod network;
pub mod notifications;
pub mod passkeys;
pub mod power;
pub mod remote_mounts;
pub mod settings;
pub mod settings_transfer;
pub mod share_links;
pub mod shared_folders;
pub mod shares;
pub mod ssh;
pub mod store;
pub mod system;
pub mod tailscale;
pub mod terminal;
pub mod two_factor;
pub mod updates;
pub mod ups;
pub mod users;
pub mod vms;
pub mod volumes;
pub mod weather;
pub mod wireguard;

pub use error::{DomainError, RuleKind};
