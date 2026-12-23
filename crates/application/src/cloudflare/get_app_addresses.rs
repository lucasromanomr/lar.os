//! Use case: read app-address settings, eligible names and current addresses.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::AppRepository;
use lar_domain::cloudflare::{
    AppAddress, AppAddressScope, AppAddressStore, Publication, PublicationStore, app_addresses, zone_for,
};
use lar_domain::gateway::{Hostname, RouteRepository};

use super::{AppAddressTunnel, plan_app_address_activation::adoption_candidate};

/// A LarOS name the administrator can choose for app addresses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppAddressChoice {
    /// The public LarOS host name.
    pub hostname: Hostname,
    /// Whether activation will adopt a rule made in the Cloudflare dashboard.
    pub hand_made: bool,
    /// The current service whose origin will change for a hand-made rule.
    pub service: Option<String>,
}

impl AppAddressChoice {
    fn publication(hostname: Hostname) -> Self {
        Self {
            hostname,
            hand_made: false,
            service: None,
        }
    }
}

/// What the administrator can see and choose in the app addresses settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppAddressesState {
    /// The chosen publication when the feature is on.
    pub chosen: Option<Hostname>,
    /// Published and adoptable names in visible zones.
    pub choices: Vec<AppAddressChoice>,
    /// Currently usable automatic addresses.
    pub addresses: Vec<AppAddress>,
}

/// Reads the current naming configuration and the apps in the install store.
#[derive(Clone)]
pub struct GetAppAddresses {
    remote: AppAddressTunnel,
    settings: Arc<dyn AppAddressStore>,
    publications: Arc<dyn PublicationStore>,
    routes: Arc<dyn RouteRepository>,
    apps: Arc<dyn AppRepository>,
}

impl std::fmt::Debug for GetAppAddresses {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetAppAddresses").finish_non_exhaustive()
    }
}

impl GetAppAddresses {
    /// Reads Cloudflare zones for the choices and local repositories for app addresses.
    pub fn new(
        remote: AppAddressTunnel,
        settings: Arc<dyn AppAddressStore>,
        publications: Arc<dyn PublicationStore>,
        routes: Arc<dyn RouteRepository>,
        apps: Arc<dyn AppRepository>,
    ) -> Self {
        Self {
            remote,
            settings,
            publications,
            routes,
            apps,
        }
    }

    /// Reads state without changing the tunnel or contacting Docker.
    pub async fn execute(&self) -> Result<AppAddressesState, DomainError> {
        let settings = self.settings.load().await?;
        let publications = self.publications.list().await?;
        if let Some(settings) = settings {
            let chosen = settings.scope.laros_name().clone();
            return Ok(AppAddressesState {
                choices: vec![AppAddressChoice::publication(chosen.clone())],
                chosen: Some(chosen),
                addresses: app_addresses(
                    &settings.scope,
                    &self.apps.list().await?,
                    &self.routes.list().await?,
                    &publications,
                    self.remote.http_port(),
                )?
                .into_values()
                .collect(),
            });
        }
        Ok(AppAddressesState {
            chosen: None,
            choices: self.choices(&publications).await?,
            addresses: Vec::new(),
        })
    }

    async fn choices(&self, publications: &[Publication]) -> Result<Vec<AppAddressChoice>, DomainError> {
        let remote = &self.remote;
        let Some(token) = remote.tokens.load_cloudflare_token().await? else {
            return Ok(Vec::new());
        };
        let zones = remote.api.zones(&token).await?;
        let mut choices: Vec<_> = publications
            .iter()
            .filter(|p| p.route_id.is_none())
            .filter_map(|p| {
                let zone = zones.iter().find(|z| z.id == p.zone_id)?;
                let zone = Hostname::parse(&zone.name).ok()?;
                AppAddressScope::new(p.hostname.clone(), zone).ok()?;
                Some(AppAddressChoice::publication(p.hostname.clone()))
            })
            .collect();
        if !remote.supports_loopback() {
            return Ok(choices);
        }
        let Some(tunnel) = remote.tunnels.load().await? else {
            return Ok(choices);
        };
        let ips = remote.network.addresses()?;
        let rules = remote.api.ingress(&token, &tunnel).await?;
        for rule in &rules {
            let Some(hostname) = rule
                .hostname
                .as_deref()
                .and_then(|name| Hostname::parse(name).ok())
            else {
                continue;
            };
            if publications.iter().any(|p| p.hostname == hostname)
                || rule.rewrites_host
                || adoption_candidate(&rules, &hostname, remote.http_port(), &ips).is_err()
            {
                continue;
            }
            let eligible_zone = zone_for(hostname.as_str(), &zones)
                .and_then(|zone| Hostname::parse(&zone.name).ok())
                .is_some_and(|zone| AppAddressScope::new(hostname.clone(), zone).is_ok());
            if eligible_zone {
                choices.push(AppAddressChoice {
                    hostname,
                    hand_made: true,
                    service: Some(rule.service.clone()),
                });
            }
        }
        Ok(choices)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::fakes::{Repo, app};
    use crate::cloudflare::PublishRequest;
    use crate::cloudflare::app_address_tests::{CONFIRMED, enable, published};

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
            w.app_address_tunnel(3000),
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
        );
        let off = get.execute().await.unwrap();
        assert_eq!(off.chosen, None);
        assert_eq!(off.choices, [AppAddressChoice::publication(chosen.clone())]);
        assert!(off.addresses.is_empty());
        enable(&w)
            .execute(&chosen, None, None, false, CONFIRMED)
            .await
            .unwrap();
        *w.api.fail_zones.lock().unwrap() = true;
        let on = get.execute().await.unwrap();
        assert_eq!(on.choices, [AppAddressChoice::publication(chosen.clone())]);
        assert_eq!(on.chosen, Some(chosen));
        assert_eq!(on.addresses.len(), 1);
        assert_eq!(on.addresses[0].hostname.as_str(), "notes-lar.example.com");
    }
}
