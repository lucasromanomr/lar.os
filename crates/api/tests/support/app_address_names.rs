//! Snapshot fixtures for the API crates, with atomic preferences and a ticket revision.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppRepository};
use lar_domain::cloudflare::{
    AppAddressChange, AppAddressNames, AppAddressSettings, AppAddressSnapshot, AppAddressStore,
    PublicationStore,
};
use lar_domain::gateway::RouteRepository;

pub struct Names {
    settings: Arc<dyn AppAddressStore>,
    publications: Arc<dyn PublicationStore>,
    routes: Arc<dyn RouteRepository>,
    apps: Arc<dyn AppRepository>,
    local: Mutex<AppAddressSnapshot>,
}

impl Names {
    pub fn new(
        settings: Arc<dyn AppAddressStore>,
        publications: Arc<dyn PublicationStore>,
        routes: Arc<dyn RouteRepository>,
        apps: Arc<dyn AppRepository>,
    ) -> Self {
        Self {
            settings,
            publications,
            routes,
            apps,
            local: Mutex::default(),
        }
    }
}

#[async_trait]
impl AppAddressNames for Names {
    async fn snapshot(&self) -> Result<AppAddressSnapshot, DomainError> {
        let settings = self.settings.load().await?;
        let publications = self.publications.list().await?;
        let routes = self.routes.list().await?;
        let apps = self.apps.list().await?;
        let local = self.local.lock().unwrap();
        Ok(AppAddressSnapshot {
            revision: local.revision,
            names: local.names.clone(),
            settings,
            publications,
            routes,
            apps,
        })
    }

    async fn change(
        &self,
        app: &AppId,
        change: &AppAddressChange,
        expected: Option<&AppAddressSettings>,
        port: u16,
    ) -> Result<(), DomainError> {
        let snapshot = self.snapshot().await?;
        snapshot.validate(app, change, port)?;
        if expected.is_some_and(|settings| snapshot.settings.as_ref() != Some(settings)) {
            return Err(DomainError::conflict(
                "app_address_scope_changed",
                "the app addresses changed, try again",
            ));
        }
        let mut local = self.local.lock().unwrap();
        let previous = local.names.get(app).cloned().unwrap_or_default();
        let next = change.apply(&previous);
        if previous != next {
            local.names.insert(app.clone(), next);
            local.revision += 1;
        }
        Ok(())
    }
}
