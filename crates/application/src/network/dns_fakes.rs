//! In-memory DNS ports for the DNS use-case tests.
#![allow(clippy::unwrap_used)]

use std::net::IpAddr;
use std::sync::Mutex;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::network::{DnsProbe, DnsSettings, DnsState};

/// Keeps what was written; the servers in use follow it.
#[derive(Debug, Default)]
pub struct FakeDns {
    pub state: Mutex<DnsState>,
}

#[async_trait]
impl DnsSettings for FakeDns {
    async fn read(&self) -> Result<DnsState, DomainError> {
        Ok(self.state.lock().unwrap().clone())
    }

    async fn write(&self, servers: &[IpAddr]) -> Result<(), DomainError> {
        let mut state = self.state.lock().unwrap();
        state.configured = servers.to_vec();
        state.in_use = servers.to_vec();
        Ok(())
    }
}

/// Every server answers except these.
#[derive(Debug, Default)]
pub struct FakeProbe(pub Vec<IpAddr>);

#[async_trait]
impl DnsProbe for FakeProbe {
    async fn answers(&self, server: IpAddr) -> bool {
        !self.0.contains(&server)
    }
}
