//! Use case: what the Remote access screen shows about DDNS.

use lar_domain::DomainError;
use lar_domain::ddns::{DdnsProvider, DdnsStatus};

use super::DdnsDeps;

/// The saved setting without its secret, and how it is going.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DdnsOverview {
    pub provider: DdnsProvider,
    pub hostname: String,
    /// The name as people type it (`casa.duckdns.org`).
    pub full_name: String,
    pub enabled: bool,
    pub status: DdnsStatus,
}

/// Use case: read the DDNS setting.
#[derive(Debug, Clone)]
pub struct GetDdns {
    deps: DdnsDeps,
}

impl GetDdns {
    pub fn new(deps: DdnsDeps) -> Self {
        Self { deps }
    }

    /// `None` while nothing is set up.
    pub async fn execute(&self) -> Result<Option<DdnsOverview>, DomainError> {
        Ok(self.deps.store.get().await?.map(|(config, status)| DdnsOverview {
            provider: config.provider,
            full_name: config.full_name(),
            hostname: config.hostname,
            enabled: config.enabled,
            status,
        }))
    }
}
