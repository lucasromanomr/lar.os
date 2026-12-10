use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::certificates::{
    Certificate, CertificateAuthority, CertificateId, CertificateStore, KeyMaterial, LocalCa,
    NetworkIdentity, ServerCertRequest, ServingCertificates,
};

use super::LocalIssuer;

type Log = Arc<Mutex<Vec<String>>>;

/// Every port of the feature, recording what was called in one shared log.
#[derive(Clone)]
pub struct Fakes {
    pub log: Log,
    pub store: Arc<FakeStore>,
    pub serving: Arc<FakeServing>,
    pub network: Arc<FakeNetwork>,
    clock: Arc<FakeClock>,
}

impl Default for Fakes {
    fn default() -> Self {
        let log = Log::default();
        Self {
            store: Arc::new(FakeStore {
                log: log.clone(),
                ..FakeStore::default()
            }),
            serving: Arc::new(FakeServing(log.clone())),
            network: Arc::new(FakeNetwork(Mutex::new(vec!["192.168.0.2".parse().unwrap()]))),
            clock: Arc::new(FakeClock(Mutex::new(
                SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000),
            ))),
            log,
        }
    }
}

impl Fakes {
    pub fn issuer(&self) -> LocalIssuer {
        LocalIssuer::new(
            Arc::new(FakeAuthority(self.log.clone())),
            self.store.clone(),
            self.serving.clone(),
            self.network.clone(),
            self.clock.clone(),
        )
    }

    pub fn calls(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    pub fn add_address(&self, ip: &str) {
        self.network.0.lock().unwrap().push(ip.parse().unwrap());
    }

    pub fn advance(&self, by: Duration) {
        *self.clock.0.lock().unwrap() += by;
    }
}

pub struct FakeClock(Mutex<SystemTime>);
impl Clock for FakeClock {
    fn now(&self) -> SystemTime {
        *self.0.lock().unwrap()
    }
}

pub struct FakeNetwork(Mutex<Vec<IpAddr>>);
impl NetworkIdentity for FakeNetwork {
    fn hostname(&self) -> Result<String, DomainError> {
        Ok("lar".into())
    }
    fn private_addresses(&self) -> Result<Vec<IpAddr>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
}

pub struct FakeAuthority(Log);
impl CertificateAuthority for FakeAuthority {
    fn create(&self, hostname: &str, _now: SystemTime) -> Result<LocalCa, DomainError> {
        self.0.lock().unwrap().push(format!("create ca {hostname}"));
        Ok(LocalCa {
            cert_pem: "ca-pem".into(),
            key_pem: "ca-key".into(),
            cert_der: b"ca-der".to_vec(),
            fingerprint: [1; 32],
        })
    }
    fn issue(&self, _ca: &LocalCa, _req: &ServerCertRequest) -> Result<KeyMaterial, DomainError> {
        self.0.lock().unwrap().push("issue".into());
        Ok(KeyMaterial {
            chain_pem: "chain".into(),
            key_pem: "key".into(),
        })
    }
}

#[derive(Default)]
pub struct FakeStore {
    log: Log,
    ca: Mutex<Option<LocalCa>>,
    certs: Mutex<HashMap<String, (Certificate, KeyMaterial)>>,
}

#[async_trait]
impl CertificateStore for FakeStore {
    async fn load_ca(&self) -> Result<Option<LocalCa>, DomainError> {
        Ok(self.ca.lock().unwrap().clone())
    }
    async fn save_ca(&self, ca: &LocalCa) -> Result<(), DomainError> {
        self.log.lock().unwrap().push("save ca".into());
        *self.ca.lock().unwrap() = Some(ca.clone());
        Ok(())
    }
    async fn delete_ca(&self) -> Result<(), DomainError> {
        *self.ca.lock().unwrap() = None;
        Ok(())
    }
    async fn list(&self) -> Result<Vec<Certificate>, DomainError> {
        Ok(self
            .certs
            .lock()
            .unwrap()
            .values()
            .map(|(c, _)| c.clone())
            .collect())
    }
    async fn load(&self, id: &CertificateId) -> Result<Option<(Certificate, KeyMaterial)>, DomainError> {
        Ok(self.certs.lock().unwrap().get(id.as_str()).cloned())
    }
    async fn save(&self, cert: &Certificate, material: &KeyMaterial) -> Result<(), DomainError> {
        self.log.lock().unwrap().push(format!("save {}", cert.id));
        self.certs
            .lock()
            .unwrap()
            .insert(cert.id.to_string(), (cert.clone(), material.clone()));
        Ok(())
    }
    async fn delete(&self, id: &CertificateId) -> Result<(), DomainError> {
        self.certs.lock().unwrap().remove(id.as_str());
        Ok(())
    }
}

pub struct FakeServing(Log);
impl ServingCertificates for FakeServing {
    fn install(&self, cert: &Certificate, _m: &KeyMaterial) -> Result<(), DomainError> {
        self.0.lock().unwrap().push(format!("install {}", cert.id));
        Ok(())
    }
    fn remove(&self, id: &CertificateId) {
        self.0.lock().unwrap().push(format!("remove {id}"));
    }
}
