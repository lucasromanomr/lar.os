//! Fake ports for `GetServerAddresses`, shared by the system route tests.

use std::net::IpAddr;
use std::sync::Arc;
use std::time::SystemTime;

use async_trait::async_trait;
use lar_application::system::GetServerAddresses;
use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::certificates::Issued;
use lar_domain::system::AddressProbe;
use lar_domain::tailscale::{ServedPort, TailscaleClient, TailscaleState, TailscaleStatus, UpOptions};

/// The use case over a machine named `LarPi` with these interface addresses (or this failure),
/// connected to Tailscale as `larpi.tail1.ts.net`.
pub fn get_addresses(ips: Result<Vec<&str>, &'static str>) -> GetServerAddresses {
    let ips = ips.map(|list| list.iter().map(|s| s.parse().unwrap()).collect());
    GetServerAddresses::new(Arc::new(Interfaces { ips }), Arc::new(Tailnet), Arc::new(Epoch))
}

struct Interfaces {
    ips: Result<Vec<IpAddr>, &'static str>,
}

#[async_trait]
impl AddressProbe for Interfaces {
    async fn hostname(&self) -> Result<String, DomainError> {
        Ok("LarPi".into())
    }
    async fn interface_ips(&self) -> Result<Vec<IpAddr>, DomainError> {
        self.ips.clone().map_err(DomainError::Unavailable)
    }
}

/// A connected Tailscale client; only `status` is read.
struct Tailnet;

#[async_trait]
impl TailscaleClient for Tailnet {
    async fn status(&self) -> Result<TailscaleStatus, DomainError> {
        let mut status = TailscaleStatus::only(TailscaleState::Running);
        status.dns_name = Some("larpi.tail1.ts.net".into());
        Ok(status)
    }
    async fn install(&self) -> Result<(), DomainError> {
        unreachable!()
    }
    async fn start_service(&self) -> Result<(), DomainError> {
        unreachable!()
    }
    async fn up(&self, _: &UpOptions) -> Result<(), DomainError> {
        unreachable!()
    }
    async fn down(&self) -> Result<(), DomainError> {
        unreachable!()
    }
    async fn logout(&self) -> Result<(), DomainError> {
        unreachable!()
    }
    async fn certificate(&self, _: &str) -> Result<Issued, DomainError> {
        unreachable!()
    }
    async fn served(&self) -> Result<Vec<ServedPort>, DomainError> {
        unreachable!()
    }
    async fn ports_in_use(&self) -> Result<Vec<u16>, DomainError> {
        unreachable!()
    }
    async fn serve(&self, _: &ServedPort) -> Result<(), DomainError> {
        unreachable!()
    }
    async fn unserve(&self, _: u16) -> Result<(), DomainError> {
        unreachable!()
    }
}

struct Epoch;

impl Clock for Epoch {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }
}
