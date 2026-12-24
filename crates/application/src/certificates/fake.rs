use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::certificates::{
    AcmeChallenge, AcmeClient, AcmeSettings, AcmeSettingsStore, ApiToken, Certificate, CertificateAuthority,
    CertificateId, CertificateStore, ChallengeMethod, ChallengeResponder, DnsProvider, DnsRecordRef, Issued,
    KeyMaterial, LocalCa, NetworkIdentity, ServerCertRequest, ServingCertificates,
};
use lar_domain::cloudflare::{CloudflareCredential, CredentialStatus, SavedCredential};

use super::{Http01Tokens, IssueAcmeCertificate, LocalIssuer};

type Log = Arc<Mutex<Vec<String>>>;

/// Every port of the feature, recording what was called in one shared log.
#[derive(Clone)]
pub struct Fakes {
    pub log: Log,
    pub store: Arc<FakeStore>,
    pub serving: Arc<FakeServing>,
    pub network: Arc<FakeNetwork>,
    pub acme_store: Arc<FakeAcmeStore>,
    pub dns: Arc<FakeDns>,
    pub tokens: Http01Tokens,
    acme: Arc<FakeAcme>,
    clock: Arc<FakeClock>,
}

impl Default for Fakes {
    fn default() -> Self {
        let log = Log::default();
        let tokens = Http01Tokens::default();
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
            acme_store: Arc::default(),
            dns: Arc::new(FakeDns(log.clone())),
            acme: Arc::new(FakeAcme {
                log: log.clone(),
                tokens: tokens.clone(),
                fail: Mutex::new(false),
            }),
            tokens,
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

    pub fn issue_acme(&self) -> IssueAcmeCertificate {
        IssueAcmeCertificate::new(
            self.acme.clone(),
            self.acme_store.clone(),
            self.store.clone(),
            self.serving.clone(),
            self.dns.clone(),
            self.tokens.clone(),
            self.acme_store.clone(),
        )
    }

    pub fn clock(&self) -> Arc<FakeClock> {
        self.clock.clone()
    }

    pub fn now(&self) -> SystemTime {
        self.clock.now()
    }

    pub fn fail_acme(&self) {
        *self.acme.fail.lock().unwrap() = true;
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
    fn addresses(&self) -> Result<Vec<IpAddr>, DomainError> {
        self.private_addresses()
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
    async fn record(&self, cert: &Certificate) -> Result<(), DomainError> {
        let mut certs = self.certs.lock().unwrap();
        let material = certs.get(cert.id.as_str()).map_or_else(
            || KeyMaterial {
                chain_pem: String::new(),
                key_pem: String::new(),
            },
            |(_, m)| m.clone(),
        );
        certs.insert(cert.id.to_string(), (cert.clone(), material));
        Ok(())
    }
}

#[derive(Default)]
pub struct FakeAcmeStore {
    settings: Mutex<Option<AcmeSettings>>,
    token: Mutex<Option<ApiToken>>,
}

#[async_trait]
impl AcmeSettingsStore for FakeAcmeStore {
    async fn load(&self) -> Result<Option<AcmeSettings>, DomainError> {
        Ok(self.settings.lock().unwrap().clone())
    }
    async fn save(&self, s: &AcmeSettings) -> Result<(), DomainError> {
        *self.settings.lock().unwrap() = Some(s.clone());
        Ok(())
    }
}

#[async_trait]
impl CloudflareCredential for FakeAcmeStore {
    async fn token(&self) -> Result<Option<ApiToken>, DomainError> {
        Ok(self.token.lock().unwrap().clone())
    }
    async fn replace_key(&self, t: &ApiToken) -> Result<(), DomainError> {
        *self.token.lock().unwrap() = Some(t.clone());
        Ok(())
    }
    async fn forget(&self) -> Result<(), DomainError> {
        *self.token.lock().unwrap() = None;
        Ok(())
    }
    async fn status(&self) -> Result<CredentialStatus, DomainError> {
        Ok(self
            .token()
            .await?
            .map_or(SavedCredential::None, SavedCredential::ApiKey)
            .status())
    }
}

pub struct FakeDns(Log);

#[async_trait]
impl DnsProvider for FakeDns {
    async fn verify(&self, token: &ApiToken) -> Result<(), DomainError> {
        if token.expose().starts_with("rejected") {
            return Err(DomainError::Invalid("Cloudflare refused the token".into()));
        }
        Ok(())
    }
    async fn create_txt(&self, _: &ApiToken, name: &str, _: &str) -> Result<DnsRecordRef, DomainError> {
        self.0.lock().unwrap().push(format!("dns create {name}"));
        Ok(DnsRecordRef {
            zone_id: "z".into(),
            record_id: "r".into(),
        })
    }
    async fn delete(&self, _: &ApiToken, _: &DnsRecordRef) -> Result<(), DomainError> {
        self.0.lock().unwrap().push("dns delete".into());
        Ok(())
    }
    async fn wait_for_txt(&self, name: &str, _: &str) -> Result<(), DomainError> {
        self.0.lock().unwrap().push(format!("dns wait {name}"));
        Ok(())
    }
}

/// Publishes one proof of the configured kind, then succeeds (90 days) or fails.
pub struct FakeAcme {
    log: Log,
    tokens: Http01Tokens,
    fail: Mutex<bool>,
}

#[async_trait]
impl AcmeClient for FakeAcme {
    async fn issue(
        &self,
        settings: &AcmeSettings,
        responder: &dyn ChallengeResponder,
    ) -> Result<Issued, DomainError> {
        self.log.lock().unwrap().push("acme issue".into());
        let challenge = match settings.method {
            ChallengeMethod::Http01 => AcmeChallenge::Http01 {
                token: "tok-1".into(),
                key_authorization: "tok-1.auth".into(),
            },
            ChallengeMethod::Dns01 => AcmeChallenge::Dns01 {
                name: format!("_acme-challenge.{}", settings.domain),
                value: "v".into(),
            },
        };
        responder.publish(&challenge).await?;
        responder.wait_until_visible().await?;
        if let Some(answer) = self.tokens.answer("tok-1") {
            self.log
                .lock()
                .unwrap()
                .push(format!("acme saw token tok-1 = {answer}"));
        }
        if *self.fail.lock().unwrap() {
            return Err(DomainError::external("acme", "rate limited by test"));
        }
        Ok(Issued {
            material: KeyMaterial {
                chain_pem: "chain".into(),
                key_pem: "key".into(),
            },
            not_after: SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000 + 90 * 86_400),
        })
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
