//! In-memory ports for the DDNS use case tests.
#![allow(clippy::unwrap_used)]

use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::ddns::{DdnsConfig, DdnsProvider, DdnsStatus, DdnsStore, DdnsUpdater, PublicIp};
use lar_domain::notifications::{NewNotification, Notifier};

use super::DdnsDeps;

#[derive(Default)]
struct State {
    saved: Option<(DdnsConfig, DdnsStatus)>,
    ip: Option<IpAddr>,
    fail: Option<DomainError>,
    updates: usize,
    notices: Vec<String>,
    now: i64,
}

/// One shared fake for every port.
#[derive(Clone, Default)]
pub struct World(Arc<Mutex<State>>);

impl World {
    pub fn new() -> Self {
        let w = Self::default();
        w.set_ip("203.0.113.7");
        w.0.lock().unwrap().now = 1_000_000;
        w
    }

    pub fn deps(&self) -> DdnsDeps {
        DdnsDeps {
            store: Arc::new(self.clone()),
            public_ip: Arc::new(self.clone()),
            updater: Arc::new(self.clone()),
            notifier: Arc::new(self.clone()),
            clock: Arc::new(self.clone()),
        }
    }

    pub fn configure(&self, enabled: bool) {
        let c = DdnsConfig::new(DdnsProvider::DuckDns, "casa", "tok", enabled).unwrap();
        self.0.lock().unwrap().saved = Some((c, DdnsStatus::default()));
    }

    pub fn set_ip(&self, ip: &str) {
        self.0.lock().unwrap().ip = Some(ip.parse().unwrap());
    }

    pub fn ip(&self) -> IpAddr {
        self.0.lock().unwrap().ip.unwrap()
    }

    pub fn fail_with(&self, e: Option<DomainError>) {
        self.0.lock().unwrap().fail = e;
    }

    pub fn advance(&self, seconds: i64) {
        self.0.lock().unwrap().now += seconds;
    }

    pub fn updates(&self) -> usize {
        self.0.lock().unwrap().updates
    }

    pub fn notices(&self) -> Vec<String> {
        self.0.lock().unwrap().notices.clone()
    }

    pub fn saved(&self) -> Option<DdnsConfig> {
        self.0.lock().unwrap().saved.as_ref().map(|(c, _)| c.clone())
    }
}

#[async_trait]
impl DdnsStore for World {
    async fn get(&self) -> Result<Option<(DdnsConfig, DdnsStatus)>, DomainError> {
        Ok(self.0.lock().unwrap().saved.clone())
    }
    async fn save(&self, config: &DdnsConfig) -> Result<(), DomainError> {
        let mut s = self.0.lock().unwrap();
        let status = s.saved.take().map(|(_, st)| st).unwrap_or_default();
        s.saved = Some((config.clone(), status));
        Ok(())
    }
    async fn clear(&self) -> Result<(), DomainError> {
        self.0.lock().unwrap().saved = None;
        Ok(())
    }
    async fn record(&self, status: &DdnsStatus) -> Result<(), DomainError> {
        if let Some((_, st)) = self.0.lock().unwrap().saved.as_mut() {
            *st = status.clone();
        }
        Ok(())
    }
}

#[async_trait]
impl PublicIp for World {
    async fn current(&self) -> Result<IpAddr, DomainError> {
        self.0
            .lock()
            .unwrap()
            .ip
            .ok_or(DomainError::Unavailable("public address"))
    }
}

#[async_trait]
impl DdnsUpdater for World {
    async fn update(&self, _: &DdnsConfig, _: IpAddr) -> Result<(), DomainError> {
        let mut s = self.0.lock().unwrap();
        s.updates += 1;
        match s.fail.as_ref() {
            Some(DomainError::Rule { code, message, .. }) => Err(DomainError::invalid(code, message.clone())),
            Some(_) => Err(DomainError::Unavailable("provider")),
            None => Ok(()),
        }
    }
}

#[async_trait]
impl Notifier for World {
    async fn notify(&self, n: NewNotification) {
        self.0.lock().unwrap().notices.push(n.code);
    }
}

impl Clock for World {
    fn now(&self) -> SystemTime {
        let secs = u64::try_from(self.0.lock().unwrap().now).unwrap();
        UNIX_EPOCH + Duration::from_secs(secs)
    }
}
