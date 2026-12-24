//! In-memory stores, runtime and network inventory for Cloudflare API tests.

use lar_domain::cloudflare::{CloudflareDisplayName, SavedTunnel};

use super::*;

#[derive(Default)]
pub(super) struct Store(Mutex<Option<SavedTunnel>>);

#[async_trait]
impl TunnelStore for Store {
    async fn load_saved(&self) -> Result<Option<SavedTunnel>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }

    async fn save_connection(
        &self,
        token: &TunnelToken,
        account_name: Option<&CloudflareDisplayName>,
        created: bool,
    ) -> Result<(), DomainError> {
        let mut row = self.0.lock().unwrap();
        let created_by_laros = created
            || row
                .as_ref()
                .is_some_and(|saved| saved.created_by_laros && saved.token.tunnel_id() == token.tunnel_id());
        *row = Some(SavedTunnel {
            token: token.clone(),
            account_name: account_name.cloned(),
            created_by_laros,
        });
        Ok(())
    }

    async fn clear(&self) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct AddressSettings(Mutex<Option<AppAddressSettings>>);

#[async_trait]
impl AppAddressStore for AddressSettings {
    async fn load(&self) -> Result<Option<AppAddressSettings>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }

    async fn save(&self, settings: &AppAddressSettings) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = Some(settings.clone());
        Ok(())
    }

    async fn activate(&self, settings: &AppAddressSettings) -> Result<(), DomainError> {
        self.save(settings).await
    }

    async fn set_auto_new_apps(&self, enabled: bool) -> Result<(), DomainError> {
        let mut row = self.0.lock().unwrap();
        let settings = row
            .as_mut()
            .ok_or_else(|| DomainError::conflict("app_address_feature_off", "turn on app addresses first"))?;
        settings.auto_new_apps = enabled;
        Ok(())
    }

    async fn clear(&self) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Connector(pub(super) Mutex<Option<String>>);

#[async_trait]
impl TunnelConnector for Connector {
    async fn state(&self) -> Result<ConnectorState, DomainError> {
        Ok(if self.0.lock().unwrap().is_some() {
            ConnectorState::Running
        } else {
            ConnectorState::Absent
        })
    }
    async fn start(&self, t: &TunnelToken) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = Some(t.expose().to_owned());
        Ok(())
    }
    async fn stop(&self) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Publications(Mutex<Vec<Publication>>);

#[async_trait]
impl PublicationStore for Publications {
    async fn list(&self) -> Result<Vec<Publication>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn insert(&self, n: NewPublication) -> Result<Publication, DomainError> {
        let mut all = self.0.lock().unwrap();
        let p = Publication {
            id: all.len() as i64 + 1,
            hostname: n.hostname,
            zone_id: n.zone_id,
            dns_record_id: n.dns_record_id,
            route_id: n.route_id,
            created_route: n.created_route,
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

/// No gateway routes: these tests publish Lar itself.
pub(super) struct NoRoutes;

#[async_trait]
impl RouteRepository for NoRoutes {
    async fn list(&self) -> Result<Vec<Route>, DomainError> {
        Ok(Vec::new())
    }
    async fn find_enabled(&self, _: &Hostname) -> Result<Option<Route>, DomainError> {
        Ok(None)
    }
    async fn insert(&self, _: NewRoute) -> Result<Route, DomainError> {
        Err(DomainError::Unavailable("routes"))
    }
    async fn update(&self, _: RouteId, _: RouteChange) -> Result<Route, DomainError> {
        Err(DomainError::NotFound("route".into()))
    }
    async fn delete(&self, _: RouteId) -> Result<(), DomainError> {
        Err(DomainError::NotFound("route".into()))
    }
}

pub(super) struct Network;

impl NetworkIdentity for Network {
    fn hostname(&self) -> Result<String, DomainError> {
        Ok("lar".into())
    }
    fn addresses(&self) -> Result<Vec<std::net::IpAddr>, DomainError> {
        self.private_addresses()
    }
    fn private_addresses(&self) -> Result<Vec<std::net::IpAddr>, DomainError> {
        Ok(vec![[192, 168, 0, 2].into()])
    }
}

#[derive(Default)]
pub(super) struct Apps(pub(super) Mutex<Vec<lar_domain::apps::InstalledApp>>);

#[async_trait]
impl lar_domain::apps::AppRepository for Apps {
    async fn list(&self) -> Result<Vec<lar_domain::apps::InstalledApp>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn get(
        &self,
        id: &lar_domain::apps::AppId,
    ) -> Result<Option<lar_domain::apps::InstalledApp>, DomainError> {
        Ok(self.list().await?.into_iter().find(|app| &app.id == id))
    }
    async fn save(&self, _: &lar_domain::apps::InstalledApp) -> Result<(), DomainError> {
        unimplemented!()
    }
    async fn delete(&self, _: &lar_domain::apps::AppId) -> Result<bool, DomainError> {
        unimplemented!()
    }
}
