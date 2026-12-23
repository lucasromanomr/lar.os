//! Use case: read app-address settings, eligible names and current addresses.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::AppRepository;
use lar_domain::certificates::AcmeSettingsStore;
use lar_domain::cloudflare::{
    AppAddress, AppAddressScope, AppAddressStore, PublicationStore, TunnelApi, app_addresses,
};
use lar_domain::gateway::{Hostname, RouteRepository};

/// What the administrator can see and choose in the app addresses settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppAddressesState {
    /// The chosen publication when the feature is on.
    pub chosen: Option<Hostname>,
    /// Publications in visible zones that can be chosen.
    pub choices: Vec<Hostname>,
    /// Currently usable automatic addresses.
    pub addresses: Vec<AppAddress>,
}

/// Reads the current naming configuration and the apps in the install store.
#[derive(Clone)]
pub struct GetAppAddresses {
    api: Arc<dyn TunnelApi>,
    tokens: Arc<dyn AcmeSettingsStore>,
    settings: Arc<dyn AppAddressStore>,
    publications: Arc<dyn PublicationStore>,
    routes: Arc<dyn RouteRepository>,
    apps: Arc<dyn AppRepository>,
    laros_port: u16,
}

impl std::fmt::Debug for GetAppAddresses {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetAppAddresses").finish_non_exhaustive()
    }
}

impl GetAppAddresses {
    /// Reads Cloudflare zones for the choices and local repositories for app addresses.
    pub fn new(
        api: Arc<dyn TunnelApi>,
        tokens: Arc<dyn AcmeSettingsStore>,
        settings: Arc<dyn AppAddressStore>,
        publications: Arc<dyn PublicationStore>,
        routes: Arc<dyn RouteRepository>,
        apps: Arc<dyn AppRepository>,
        laros_port: u16,
    ) -> Self {
        Self {
            api,
            tokens,
            settings,
            publications,
            routes,
            apps,
            laros_port,
        }
    }

    /// Reads state without changing the tunnel or contacting Docker.
    pub async fn execute(&self) -> Result<AppAddressesState, DomainError> {
        let settings = self.settings.load().await?;
        let publications = self.publications.list().await?;
        if let Some(settings) = settings {
            let chosen = settings.scope.laros_name().clone();
            return Ok(AppAddressesState {
                choices: vec![chosen.clone()],
                chosen: Some(chosen),
                addresses: app_addresses(
                    &settings.scope,
                    &self.apps.list().await?,
                    &self.routes.list().await?,
                    &publications,
                    self.laros_port,
                )?
                .into_values()
                .collect(),
            });
        }
        let zones = match self.tokens.load_cloudflare_token().await? {
            Some(token) => self.api.zones(&token).await?,
            None => Vec::new(),
        };
        let choices = publications
            .iter()
            .filter(|p| p.route_id.is_none())
            .filter_map(|p| {
                let zone = zones.iter().find(|z| z.id == p.zone_id)?;
                let zone = Hostname::parse(&zone.name).ok()?;
                AppAddressScope::new(p.hostname.clone(), zone).ok()?;
                Some(p.hostname.clone())
            })
            .collect();
        Ok(AppAddressesState {
            chosen: None,
            choices,
            addresses: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::fakes::{Repo, app};
    use crate::cloudflare::PublishRequest;
    use crate::cloudflare::app_address_tests::{enable, published};

    #[tokio::test]
    async fn reads_eligible_names_and_current_http_addresses() {
        let (w, chosen, _) = published("lar.example.com").await;
        w.publish()
            .execute(PublishRequest {
                hostname: Hostname::parse("lar.deep.example.com").unwrap(),
                route_id: None,
            })
            .await
            .unwrap();
        let get = GetAppAddresses::new(
            w.api.clone(),
            w.tokens.clone(),
            w.addresses.clone(),
            w.publications.clone(),
            w.routes.clone(),
            Arc::new(Repo(vec![
                app("notes"),
                lar_domain::apps::InstalledApp {
                    web_port: Some(3000),
                    ..app("loop")
                },
                lar_domain::apps::InstalledApp {
                    web_port: None,
                    ..app("worker")
                },
                lar_domain::apps::InstalledApp {
                    web_scheme: lar_domain::apps::WebScheme::Https,
                    ..app("tls")
                },
            ])),
            3000,
        );
        let off = get.execute().await.unwrap();
        assert_eq!(off.chosen, None);
        assert_eq!(off.choices, std::slice::from_ref(&chosen));
        assert!(off.addresses.is_empty());
        enable(&w).execute(&chosen, None, false).await.unwrap();
        *w.api.fail_zones.lock().unwrap() = true;
        let on = get.execute().await.unwrap();
        assert_eq!(on.choices, std::slice::from_ref(&chosen));
        assert_eq!(on.chosen, Some(chosen));
        assert_eq!(on.addresses.len(), 1);
        assert_eq!(on.addresses[0].hostname.as_str(), "notes-lar.example.com");
    }
}
