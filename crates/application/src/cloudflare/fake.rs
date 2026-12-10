//! In-memory tunnel store and connector for the use case tests.

use std::sync::Mutex;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::cloudflare::{ConnectorState, TunnelConnector, TunnelStore, TunnelToken};

#[derive(Default)]
pub struct FakeStore(pub Mutex<Option<TunnelToken>>);

#[async_trait]
impl TunnelStore for FakeStore {
    async fn load(&self) -> Result<Option<TunnelToken>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn save(&self, t: &TunnelToken) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = Some(t.clone());
        Ok(())
    }
    async fn clear(&self) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

/// Starts as `Absent`; `start` makes it `Running`, `stop` makes it `Absent`.
pub struct FakeConnector {
    pub state: Mutex<ConnectorState>,
    pub started: Mutex<Vec<String>>,
}

impl Default for FakeConnector {
    fn default() -> Self {
        Self {
            state: Mutex::new(ConnectorState::Absent),
            started: Mutex::default(),
        }
    }
}

#[async_trait]
impl TunnelConnector for FakeConnector {
    async fn state(&self) -> Result<ConnectorState, DomainError> {
        Ok(*self.state.lock().unwrap())
    }
    async fn start(&self, t: &TunnelToken) -> Result<(), DomainError> {
        self.started.lock().unwrap().push(t.tunnel_id().to_owned());
        *self.state.lock().unwrap() = ConnectorState::Running;
        Ok(())
    }
    async fn stop(&self) -> Result<(), DomainError> {
        *self.state.lock().unwrap() = ConnectorState::Absent;
        Ok(())
    }
}

pub const ID: &str = "6ff42ae2-765d-4adf-8112-31c55c1551ef";

/// A valid token for tunnel [`ID`] (base64 of `{"a":"acc","t":ID,"s":"c2Vj"}`).
pub const TOKEN: &str =
    "eyJhIjoiYWNjIiwidCI6IjZmZjQyYWUyLTc2NWQtNGFkZi04MTEyLTMxYzU1YzE1NTFlZiIsInMiOiJjMlZqIn0=";

pub fn token() -> TunnelToken {
    TunnelToken::parse(TOKEN).unwrap()
}
