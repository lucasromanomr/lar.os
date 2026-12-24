//! Use case: read app-address settings, eligible names and current addresses.

use lar_domain::DomainError;
use lar_domain::apps::InstalledApp;
use lar_domain::cloudflare::{AppAddress, AppAddressEntry, AppAddressScope, Publication, zone_for};
use lar_domain::gateway::Hostname;

use super::{
    AppAddressTunnel, ResolveTunnelHost, hand_made_app_addresses,
    plan_app_address_activation::adoption_candidate,
};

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

/// One installed app and its resolved address for the settings list.
#[derive(Debug, Clone, PartialEq)]
pub struct AppAddressRow {
    /// The installed app's identity, name and icon.
    pub app: InstalledApp,
    /// The current address and available state.
    pub address: AppAddressEntry,
    /// Distinct direct Cloudflare hostnames, ordered as they appear in the tunnel.
    pub hand_made_hostnames: Vec<Hostname>,
}

/// What the administrator can see and choose in the app addresses settings.
#[derive(Debug, Clone, PartialEq)]
pub struct AppAddressesState {
    /// The chosen publication when the feature is on.
    pub chosen: Option<Hostname>,
    /// Whether new installs get an address automatically.
    pub auto_new_apps: bool,
    /// DNS zone of the active app-address configuration.
    pub zone: Option<Hostname>,
    /// Published and adoptable names in visible zones.
    pub choices: Vec<AppAddressChoice>,
    /// Currently usable automatic addresses.
    pub addresses: Vec<AppAddress>,
    /// Every installed app, even when its address is unavailable.
    pub apps: Vec<AppAddressRow>,
    /// Whether manual tunnel rules could be inspected.
    pub hand_made_known: bool,
}

/// Reads the current naming configuration and the apps in the install store.
#[derive(Clone)]
pub struct GetAppAddresses {
    remote: AppAddressTunnel,
    resolver: ResolveTunnelHost,
}

impl std::fmt::Debug for GetAppAddresses {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetAppAddresses").finish_non_exhaustive()
    }
}

impl GetAppAddresses {
    /// Reads Cloudflare zones for the choices and local repositories for app addresses.
    pub fn new(remote: AppAddressTunnel, resolver: ResolveTunnelHost) -> Self {
        Self { remote, resolver }
    }

    /// Reads local rows even when Cloudflare cannot report its manual rules.
    pub async fn execute(&self) -> Result<AppAddressesState, DomainError> {
        let mut view = self.resolver.read_fresh_view().await?;
        let scope = view.snapshot.settings.as_ref().map(|s| &s.scope);
        let chosen = scope.map(|scope| scope.laros_name().clone());
        let zone = scope.map(|scope| scope.zone().clone());
        let choices = if let Some(chosen) = chosen.as_ref() {
            vec![AppAddressChoice::publication(chosen.clone())]
        } else {
            self.choices(&view.snapshot.publications)
                .await
                .unwrap_or_default()
        };
        let mut manual = match (
            hand_made_app_addresses::ingress(&self.remote).await,
            self.remote.network.addresses(),
        ) {
            (Ok(Some(rules)), Ok(ips)) => Some(hand_made_app_addresses::direct_hosts(
                &view.snapshot,
                &rules,
                &ips,
                self.remote.http_port(),
            )),
            _ => None,
        };
        let apps = view
            .snapshot
            .apps
            .into_iter()
            .filter_map(|app| {
                let address = view.directory.entries.remove(&app.id)?;
                let hand_made_hostnames = manual
                    .as_mut()
                    .and_then(|hosts| hosts.remove(&app.id))
                    .unwrap_or_default();
                Some(AppAddressRow {
                    app,
                    address,
                    hand_made_hostnames,
                })
            })
            .collect();
        Ok(AppAddressesState {
            chosen,
            auto_new_apps: view.snapshot.settings.is_none_or(|s| s.auto_new_apps),
            zone,
            choices,
            addresses: view.directory.hosts.into_values().collect(),
            apps,
            hand_made_known: manual.is_some(),
        })
    }

    async fn choices(&self, publications: &[Publication]) -> Result<Vec<AppAddressChoice>, DomainError> {
        let remote = &self.remote;
        let Some(token) = remote.discovery_token().await? else {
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
    use crate::cloudflare::test_address_names::resolver;
    use std::sync::Arc;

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
            resolver(
                &w,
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
            ),
        );
        let off = get.execute().await.unwrap();
        assert_eq!(off.chosen, None);
        assert_eq!(off.zone, None);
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
        assert_eq!(on.zone.unwrap().as_str(), "example.com");
        assert_eq!(on.addresses.len(), 1);
        assert_eq!(on.addresses[0].hostname.as_str(), "notes-lar.example.com");
    }
}
