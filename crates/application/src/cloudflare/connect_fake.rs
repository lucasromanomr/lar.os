//! Test doubles for connecting and deleting tunnels.

use std::net::IpAddr;
use std::sync::Mutex;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{
    AccountTunnel, AccountZone, ConnectorState, TunnelAccount, TunnelAdmin, TunnelConnector, TunnelToken,
};
use lar_domain::system::AddressProbe;

use super::fake::{FakeConnector, ID, token};

pub(super) fn account(id: &str) -> TunnelAccount {
    TunnelAccount {
        id: id.into(),
        name: id.into(),
    }
}

pub(super) fn zone(account: Option<&str>, active: bool) -> AccountZone {
    AccountZone {
        id: "zone".into(),
        account: account.map(self::account),
        active,
    }
}

pub(super) fn tunnel(local: bool) -> AccountTunnel {
    AccountTunnel {
        id: ID.into(),
        name: "existing".into(),
        managed_locally: local,
        connector_running: true,
    }
}

pub(super) struct FakeAdmin {
    pub zones: Mutex<Vec<AccountZone>>,
    pub accounts: Mutex<Vec<TunnelAccount>>,
    pub tunnels: Mutex<Vec<AccountTunnel>>,
    pub ingress: Mutex<Vec<(String, String)>>,
    pub calls: Mutex<Vec<String>>,
    pub conflicts: Mutex<usize>,
    pub failure: Mutex<Option<(&'static str, &'static str)>>,
}

impl Default for FakeAdmin {
    fn default() -> Self {
        Self {
            zones: Mutex::new(vec![zone(Some("acc"), true)]),
            accounts: Mutex::default(),
            tunnels: Mutex::default(),
            ingress: Mutex::default(),
            calls: Mutex::default(),
            conflicts: Mutex::default(),
            failure: Mutex::default(),
        }
    }
}

impl FakeAdmin {
    fn record(&self, call: &str) -> Result<(), DomainError> {
        self.calls.lock().unwrap().push(call.to_owned());
        if let Some((failed, code)) = *self.failure.lock().unwrap()
            && call == failed
        {
            return Err(DomainError::invalid(code, code));
        }
        Ok(())
    }
}

#[async_trait]
impl TunnelAdmin for FakeAdmin {
    async fn zones(&self, _: &ApiToken, account: Option<&str>) -> Result<Vec<AccountZone>, DomainError> {
        match account {
            Some(id) => self.record(&format!("zones {id}"))?,
            None => self.record("zones")?,
        }
        Ok(self.zones.lock().unwrap().clone())
    }
    async fn accounts(&self, _: &ApiToken) -> Result<Vec<TunnelAccount>, DomainError> {
        self.record("accounts")?;
        Ok(self.accounts.lock().unwrap().clone())
    }
    async fn check_dns(&self, _: &ApiToken, _: &str) -> Result<(), DomainError> {
        self.record("dns")
    }
    async fn check_tunnel(&self, _: &ApiToken, _: &str, _: &str) -> Result<(), DomainError> {
        self.record("saved")
    }
    async fn tunnels(&self, _: &ApiToken, _: &str) -> Result<Vec<AccountTunnel>, DomainError> {
        self.record("list")?;
        Ok(self.tunnels.lock().unwrap().clone())
    }
    async fn ingress(&self, _: &ApiToken, _: &str, _: &str) -> Result<Vec<(String, String)>, DomainError> {
        self.record("ingress")?;
        Ok(self.ingress.lock().unwrap().clone())
    }
    async fn create(&self, _: &ApiToken, _: &str, name: &str) -> Result<Option<String>, DomainError> {
        self.record(&format!("create {name}"))?;
        tokio::task::yield_now().await;
        let mut conflicts = self.conflicts.lock().unwrap();
        if *conflicts > 0 {
            *conflicts -= 1;
            return Ok(None);
        }
        Ok(Some(ID.into()))
    }
    async fn connector_token(&self, _: &ApiToken, _: &str, _: &str) -> Result<TunnelToken, DomainError> {
        self.record("token")?;
        Ok(token())
    }
    async fn clean_connections(&self, _: &ApiToken, _: &str, id: &str) -> Result<(), DomainError> {
        assert_eq!(id, ID);
        self.record("clean")
    }
    async fn delete(&self, _: &ApiToken, _: &str, id: &str) -> Result<(), DomainError> {
        assert_eq!(id, ID);
        self.record("delete")
    }
}

pub(super) struct Addresses;

#[async_trait]
impl AddressProbe for Addresses {
    async fn hostname(&self) -> Result<String, DomainError> {
        Ok("example.com".into())
    }
    async fn interface_ips(&self) -> Result<Vec<IpAddr>, DomainError> {
        Ok(vec!["192.0.2.4".parse().unwrap()])
    }
}

#[derive(Default)]
pub(super) struct Connector {
    pub inner: FakeConnector,
    pub fail_start: Mutex<bool>,
    pub stops: Mutex<usize>,
}

#[async_trait]
impl TunnelConnector for Connector {
    async fn state(&self) -> Result<ConnectorState, DomainError> {
        self.inner.state().await
    }
    async fn start(&self, token: &TunnelToken) -> Result<(), DomainError> {
        self.inner.start(token).await?;
        if *self.fail_start.lock().unwrap() {
            return Err(DomainError::Unavailable("connector"));
        }
        Ok(())
    }
    async fn stop(&self) -> Result<(), DomainError> {
        *self.stops.lock().unwrap() += 1;
        self.inner.stop().await
    }
}
