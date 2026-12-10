//! A scripted Tailscale client for the use case tests.

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::certificates::{Issued, KeyMaterial};
use lar_domain::tailscale::{TailscaleClient, TailscaleState, TailscaleStatus, UpOptions};

/// Answers with `status` and records every call in `log`.
#[derive(Clone)]
pub struct FakeClient {
    pub status: Arc<Mutex<TailscaleStatus>>,
    pub log: Arc<Mutex<Vec<String>>>,
}

impl FakeClient {
    pub fn new(state: TailscaleState) -> Self {
        Self {
            status: Arc::new(Mutex::new(TailscaleStatus::only(state))),
            log: Arc::default(),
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
    async fn down(&self) -> Result<(), DomainError> {
        self.note("down");
        Ok(())
    }
    async fn logout(&self) -> Result<(), DomainError> {
        self.note("logout");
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
