//! An SSH server in memory for the use case tests.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::ssh::{SshService, SshStatus};
use lar_domain::tailscale::TailscaleState;

use crate::tailscale::GetTailscaleStatus;
use crate::tailscale::fake::FakeClient;

/// Keeps the state and records every change.
#[derive(Default)]
pub struct FakeSsh {
    pub status: Mutex<SshStatus>,
    pub log: Mutex<Vec<String>>,
    /// Every change fails while set.
    pub fail: Mutex<bool>,
}

impl FakeSsh {
    pub fn installed() -> Self {
        let fake = Self::default();
        fake.status.lock().unwrap().installed = true;
        fake
    }

    pub fn calls(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    fn change(&self, call: String, apply: impl FnOnce(&mut SshStatus)) -> Result<(), DomainError> {
        if *self.fail.lock().unwrap() {
            return Err(DomainError::external("systemctl", "failed"));
        }
        self.log.lock().unwrap().push(call);
        apply(&mut self.status.lock().unwrap());
        Ok(())
    }
}

#[async_trait]
impl SshService for FakeSsh {
    async fn status(&self) -> Result<SshStatus, DomainError> {
        Ok(*self.status.lock().unwrap())
    }

    async fn set_running(&self, on: bool) -> Result<(), DomainError> {
        self.change(format!("running {on}"), |s| {
            s.running = on;
            s.enabled_at_boot = on;
        })
    }

    async fn set_tailnet_only(&self, on: bool) -> Result<(), DomainError> {
        self.change(format!("tailnet_only {on}"), |s| s.tailnet_only = on)
    }
}

/// A Tailscale client in `state` and the use case that reads it.
pub fn tailscale(state: TailscaleState) -> (FakeClient, GetTailscaleStatus) {
    let client = FakeClient::new(state);
    let get = GetTailscaleStatus::new(Arc::new(client.clone()));
    (client, get)
}
