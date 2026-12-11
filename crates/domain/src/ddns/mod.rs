//! Dynamic DNS: keep a name pointing at this home's public address as the provider changes it.

mod config;
mod ports;
mod status;

pub use config::{DdnsConfig, DdnsProvider};
pub use ports::{DdnsStore, DdnsUpdater, PublicIp};
pub use status::{DdnsStatus, REFRESH_SECONDS};
