//! Dynamic DNS adapters: the public address, the providers' update calls and the saved setting.

mod http_ddns_updater;
mod http_public_ip;
mod sqlite_ddns_store;

pub use http_ddns_updater::HttpDdnsUpdater;
pub use http_public_ip::HttpPublicIp;
pub use sqlite_ddns_store::SqliteDdnsStore;

use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use lar_domain::DomainError;

/// A client that only speaks IPv4, so both the address seen and the record written are A
/// records. Errors never carry the URL: DuckDNS tokens and custom links live in it.
fn client() -> Result<reqwest::Client, DomainError> {
    crate::certificates::install_crypto_provider();
    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .local_address(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
        .user_agent("LarOS")
        .build()
        .map_err(|e| DomainError::external("http client", e))
}

fn unreachable(what: &'static str, e: reqwest::Error) -> DomainError {
    DomainError::external(what, e.without_url())
}
