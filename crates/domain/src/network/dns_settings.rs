use std::net::IpAddr;

use async_trait::async_trait;

use crate::DomainError;

/// The DNS servers the machine is set to and the ones it really asks now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DnsState {
    /// Servers LarOS set for the whole machine; empty = each connection's own.
    pub configured: Vec<IpAddr>,
    /// Servers in use now, from every connection, without repeats.
    pub in_use: Vec<IpAddr>,
}

/// Port: the machine-wide DNS servers, kept across restarts by the network manager.
#[async_trait]
pub trait DnsSettings: Send + Sync {
    async fn read(&self) -> Result<DnsState, DomainError>;
    /// Sets `servers` for every connection; empty goes back to each connection's own.
    async fn write(&self, servers: &[IpAddr]) -> Result<(), DomainError>;
}

/// Port: asks one DNS server a question to see that it answers.
#[async_trait]
pub trait DnsProbe: Send + Sync {
    /// `true` when `server` gave a proper answer in time.
    async fn answers(&self, server: IpAddr) -> bool;
}
