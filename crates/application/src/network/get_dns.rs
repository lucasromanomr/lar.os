use std::net::IpAddr;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::network::{DnsChoice, DnsSettings};

/// What the DNS group shows: the choice and the servers really asked now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnsStatus {
    pub choice: DnsChoice,
    pub in_use: Vec<IpAddr>,
}

/// Use case: read the machine's DNS servers.
#[derive(Clone)]
pub struct GetDns {
    settings: Arc<dyn DnsSettings>,
}

opaque_debug!(GetDns);

impl GetDns {
    pub fn new(settings: Arc<dyn DnsSettings>) -> Self {
        Self { settings }
    }

    pub async fn execute(&self) -> Result<DnsStatus, DomainError> {
        let state = self.settings.read().await?;
        Ok(DnsStatus {
            choice: DnsChoice::from_servers(state.configured),
            in_use: state.in_use,
        })
    }
}
