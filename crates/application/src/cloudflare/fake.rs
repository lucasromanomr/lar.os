//! In-memory ports for the Cloudflare use case tests.

use std::{net::IpAddr, sync::Mutex};

use async_trait::async_trait;
use lar_domain::DomainError;

use lar_domain::certificates::{AcmeSettings, AcmeSettingsStore, ApiToken, NetworkIdentity};
use lar_domain::cloudflare::{
    AppAddressSettings, AppAddressStore, CloudflareCredential, ConnectorState, NewPublication, Publication,
    PublicationStore, TunnelConnector, TunnelStore, TunnelToken,
};

pub(super) use super::fake_tunnel_api::FakeApi;

pub struct LocalNetwork;

impl NetworkIdentity for LocalNetwork {
    fn hostname(&self) -> Result<String, DomainError> {
        Ok("laros".into())
    }

    fn addresses(&self) -> Result<Vec<IpAddr>, DomainError> {
        Ok(vec![IpAddr::from([192, 168, 1, 12])])
    }

    fn private_addresses(&self) -> Result<Vec<IpAddr>, DomainError> {
        self.addresses()
    }
}

#[derive(Default)]
pub struct FakeStore(
    pub Mutex<Option<TunnelToken>>,
    pub Mutex<bool>,
    Mutex<Option<String>>,
);

impl FakeStore {
    /// While set, `save` fails.
    pub fn fail_save(&self) -> &Mutex<bool> {
        &self.1
    }
}

#[async_trait]
impl TunnelStore for FakeStore {
    async fn load(&self) -> Result<Option<TunnelToken>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn save(&self, t: &TunnelToken) -> Result<(), DomainError> {
        if *self.1.lock().unwrap() {
            return Err(DomainError::external("sqlite", "disk full"));
        }
        *self.0.lock().unwrap() = Some(t.clone());
        let mut owner = self.2.lock().unwrap();
        if owner.as_deref() != Some(t.tunnel_id()) {
            *owner = None;
        }
        Ok(())
    }
    async fn save_created(&self, t: &TunnelToken) -> Result<(), DomainError> {
        self.save(t).await?;
        *self.2.lock().unwrap() = Some(t.tunnel_id().to_owned());
        Ok(())
    }
    async fn created_by_laros(&self) -> Result<bool, DomainError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|token| self.2.lock().unwrap().as_deref() == Some(token.tunnel_id())))
    }
    async fn clear(&self) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = None;
        *self.2.lock().unwrap() = None;
        Ok(())
    }
}

#[derive(Default)]
pub struct FakeAddressStore {
    pub state: Mutex<Option<AppAddressSettings>>,
    pub fail_save: Mutex<bool>,
    pub fail_clear: Mutex<bool>,
}

#[async_trait]
impl AppAddressStore for FakeAddressStore {
    async fn load(&self) -> Result<Option<AppAddressSettings>, DomainError> {
        Ok(self.state.lock().unwrap().clone())
    }

    async fn save(&self, settings: &AppAddressSettings) -> Result<(), DomainError> {
        if *self.fail_save.lock().unwrap() {
            return Err(DomainError::external("sqlite", "write failed"));
        }
        *self.state.lock().unwrap() = Some(settings.clone());
        Ok(())
    }

    async fn clear(&self) -> Result<(), DomainError> {
        if *self.fail_clear.lock().unwrap() {
            return Err(DomainError::external("sqlite", "delete failed"));
        }
        *self.state.lock().unwrap() = None;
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

/// A synthetic token for a different tunnel.
pub fn alternate_token() -> TunnelToken {
    TunnelToken::parse(
        "eyJhIjoidGVzdCIsInQiOiI4MTQwY2FiMy1lOTlmLTQ4OTAtOWMxYi0wOGQzMThhYmNhNjEiLCJzIjoiZEdWemRBPT0ifQ==",
    )
    .unwrap()
}

/// The saved Cloudflare API token (only the token half of the ACME store).
#[derive(Default)]
pub struct FakeTokens(pub Mutex<Option<ApiToken>>);

impl FakeTokens {
    pub fn with_token() -> Self {
        Self(Mutex::new(Some(
            ApiToken::parse("abcdefghijklmnopqrstuvwxyz").unwrap(),
        )))
    }
}

#[async_trait]
impl AcmeSettingsStore for FakeTokens {
    async fn load(&self) -> Result<Option<AcmeSettings>, DomainError> {
        Ok(None)
    }
    async fn save(&self, _: &AcmeSettings) -> Result<(), DomainError> {
        Ok(())
    }
    async fn load_cloudflare_token(&self) -> Result<Option<ApiToken>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn save_cloudflare_token(&self, t: &ApiToken) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = Some(t.clone());
        Ok(())
    }
}

#[async_trait]
impl CloudflareCredential for FakeTokens {
    async fn token(&self) -> Result<Option<ApiToken>, DomainError> {
        self.load_cloudflare_token().await
    }
}

#[derive(Default)]
pub struct FakePublications(pub Mutex<Vec<Publication>>, pub Mutex<bool>);

#[async_trait]
impl PublicationStore for FakePublications {
    async fn list(&self) -> Result<Vec<Publication>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn insert(&self, new: NewPublication) -> Result<Publication, DomainError> {
        if *self.1.lock().unwrap() {
            return Err(DomainError::external("sqlite", "insert failed"));
        }
        let mut all = self.0.lock().unwrap();
        if all.iter().any(|p| p.hostname == new.hostname) {
            return Err(DomainError::Conflict("published".into()));
        }
        let p = Publication {
            id: all.len() as i64 + 1,
            hostname: new.hostname,
            zone_id: new.zone_id,
            dns_record_id: new.dns_record_id,
            route_id: new.route_id,
            created_route: new.created_route,
        };
        all.push(p.clone());
        Ok(p)
    }
    async fn delete(&self, id: i64) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let before = all.len();
        all.retain(|p| p.id != id);
        if all.len() == before {
            return Err(DomainError::NotFound("publication".into()));
        }
        Ok(())
    }
}
