//! A scripted Tailscale client for the use case tests.

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::certificates::{Issued, KeyMaterial};
use lar_domain::gateway::RouteId;
use lar_domain::tailscale::{
    AuthKey, Exposure, ExposureListeners, ExposureMode, ExposurePort, ExposureStore, ServedPort,
    TailscaleClient, TailscaleSettingsStore, TailscaleState, TailscaleStatus, UpOptions,
};

/// Answers with `status` and records every call in `log`.
#[derive(Clone)]
pub struct FakeClient {
    pub status: Arc<Mutex<TailscaleStatus>>,
    pub log: Arc<Mutex<Vec<String>>>,
    pub served: Arc<Mutex<Vec<ServedPort>>>,
    /// Ports Tailscale serves for something other than LarOS.
    pub foreign: Arc<Mutex<Vec<u16>>>,
    /// `unserve` fails while set.
    pub unserve_fails: Arc<Mutex<bool>>,
    /// `serve` fails for these ports.
    pub serve_fails: Arc<Mutex<Vec<u16>>>,
    /// What `current_options` answers.
    pub current: Arc<Mutex<Option<UpOptions>>>,
}

impl FakeClient {
    pub fn new(state: TailscaleState) -> Self {
        Self {
            status: Arc::new(Mutex::new(TailscaleStatus::only(state))),
            log: Arc::default(),
            served: Arc::default(),
            foreign: Arc::default(),
            unserve_fails: Arc::default(),
            serve_fails: Arc::default(),
            current: Arc::default(),
        }
    }

    pub fn calls(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    fn note(&self, call: impl Into<String>) {
        self.log.lock().unwrap().push(call.into());
    }
}

#[async_trait]
impl TailscaleClient for FakeClient {
    async fn status(&self) -> Result<TailscaleStatus, DomainError> {
        Ok(self.status.lock().unwrap().clone())
    }
    async fn install(&self) -> Result<(), DomainError> {
        self.note("install");
        self.status.lock().unwrap().state = TailscaleState::NeedsLogin;
        Ok(())
    }
    async fn start_service(&self) -> Result<(), DomainError> {
        self.note("start_service");
        Ok(())
    }
    async fn up(&self, o: &UpOptions) -> Result<(), DomainError> {
        self.note(format!("up ssh={} key={}", o.ssh, o.auth_key.is_some()));
        Ok(())
    }
    async fn current_options(&self) -> Result<Option<UpOptions>, DomainError> {
        Ok(self.current.lock().unwrap().clone())
    }
    async fn down(&self) -> Result<(), DomainError> {
        self.note("down");
        Ok(())
    }
    async fn logout(&self) -> Result<(), DomainError> {
        self.note("logout");
        Ok(())
    }
    async fn served(&self) -> Result<Vec<ServedPort>, DomainError> {
        Ok(self.served.lock().unwrap().clone())
    }
    async fn ports_in_use(&self) -> Result<Vec<u16>, DomainError> {
        let served = self
            .served
            .lock()
            .unwrap()
            .iter()
            .map(|s| s.port)
            .collect::<Vec<_>>();
        Ok(served
            .into_iter()
            .chain(self.foreign.lock().unwrap().iter().copied())
            .collect())
    }
    async fn serve(&self, entry: &ServedPort) -> Result<(), DomainError> {
        self.note(format!(
            "serve {}->{} funnel={}",
            entry.port, entry.target_port, entry.funnel
        ));
        if self.serve_fails.lock().unwrap().contains(&entry.port) {
            return Err(DomainError::external("tailscale", "refused"));
        }
        let mut served = self.served.lock().unwrap();
        served.retain(|s| s.port != entry.port);
        served.push(*entry);
        Ok(())
    }
    async fn unserve(&self, port: u16) -> Result<(), DomainError> {
        self.note(format!("unserve {port}"));
        if *self.unserve_fails.lock().unwrap() {
            return Err(DomainError::external("tailscale", "still served"));
        }
        self.served.lock().unwrap().retain(|s| s.port != port);
        Ok(())
    }
    async fn certificate(&self, name: &str) -> Result<Issued, DomainError> {
        self.note(format!("cert {name}"));
        Ok(Issued {
            material: KeyMaterial {
                chain_pem: format!("chain for {name}"),
                key_pem: "key".into(),
            },
            not_after: SystemTime::UNIX_EPOCH + Duration::from_secs(1_900_000_000),
        })
    }
}

/// Exposures in memory; ids count from 1.
#[derive(Default)]
pub struct FakeExposures(pub Mutex<Vec<Exposure>>);

#[async_trait]
impl ExposureStore for FakeExposures {
    async fn list(&self) -> Result<Vec<Exposure>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn insert(
        &self,
        route_id: RouteId,
        mode: ExposureMode,
        port: ExposurePort,
        internal_port: u16,
    ) -> Result<Exposure, DomainError> {
        let mut all = self.0.lock().unwrap();
        if all.iter().any(|e| e.port == port) {
            return Err(DomainError::Conflict("port taken".into()));
        }
        let e = Exposure {
            id: i64::try_from(all.len()).unwrap() + 1,
            route_id,
            mode,
            port,
            internal_port,
        };
        all.push(e.clone());
        Ok(e)
    }
    async fn set_internal_port(&self, id: i64, internal_port: u16) -> Result<(), DomainError> {
        for e in self.0.lock().unwrap().iter_mut().filter(|e| e.id == id) {
            e.internal_port = internal_port;
        }
        Ok(())
    }
    async fn delete(&self, id: i64) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let before = all.len();
        all.retain(|e| e.id != id);
        if all.len() == before {
            return Err(DomainError::NotFound("exposure".into()));
        }
        Ok(())
    }
}

/// Hands out loopback ports from 41000 up; a preferred port listed in `busy` is refused.
#[derive(Default)]
pub struct FakeListeners {
    pub open: Mutex<Vec<(RouteId, u16)>>,
    pub busy: Mutex<Vec<u16>>,
    next: Mutex<u16>,
}

#[async_trait]
impl ExposureListeners for FakeListeners {
    async fn open(&self, route_id: RouteId, preferred: Option<u16>) -> Result<u16, DomainError> {
        let port = match preferred.filter(|p| !self.busy.lock().unwrap().contains(p)) {
            Some(p) => p,
            None => {
                let mut next = self.next.lock().unwrap();
                *next += 1;
                41_000 + *next
            }
        };
        self.open.lock().unwrap().push((route_id, port));
        Ok(port)
    }
    fn close(&self, port: u16) {
        self.open.lock().unwrap().retain(|(_, p)| *p != port);
    }
}

/// Kept Tailscale settings in memory.
#[derive(Default)]
pub struct MemorySettings(Mutex<Option<UpOptions>>);

impl MemorySettings {
    /// Settings saved before, with `key` kept.
    pub fn with_key(key: &str) -> Self {
        Self(Mutex::new(Some(UpOptions {
            auth_key: Some(AuthKey::parse(key).unwrap()),
            ..UpOptions::default()
        })))
    }

    pub fn get(&self) -> Option<UpOptions> {
        self.0.lock().unwrap().clone()
    }
}

#[async_trait]
impl TailscaleSettingsStore for MemorySettings {
    async fn load(&self) -> Result<Option<UpOptions>, DomainError> {
        Ok(self.get())
    }
    async fn save(&self, options: &UpOptions) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = Some(options.clone());
        Ok(())
    }
}
