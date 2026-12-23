//! Use case: resolve app addresses for a request at a published LarOS host.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::AppRepository;
use lar_domain::cloudflare::{AppAddressStore, PublicationStore, app_addresses};
use lar_domain::gateway::{Hostname, RouteRepository};

/// Computes request-local public hostnames from the current publications and app records.
#[derive(Clone)]
pub struct ListAppPublicHosts {
    settings: Arc<dyn AppAddressStore>,
    publications: Arc<dyn PublicationStore>,
    routes: Arc<dyn RouteRepository>,
    apps: Arc<dyn AppRepository>,
    laros_port: u16,
}

impl std::fmt::Debug for ListAppPublicHosts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListAppPublicHosts").finish_non_exhaustive()
    }
}

impl ListAppPublicHosts {
    /// Shares the repositories used by the tunnel gateway.
    pub fn new(
        settings: Arc<dyn AppAddressStore>,
        publications: Arc<dyn PublicationStore>,
        routes: Arc<dyn RouteRepository>,
        apps: Arc<dyn AppRepository>,
        laros_port: u16,
    ) -> Self {
        Self {
            settings,
            publications,
            routes,
            apps,
            laros_port,
        }
    }

    /// Lists hosts for the already visible apps, only from a public name of LarOS itself.
    /// The caller must validate tunnel provenance and HTTPS.
    pub async fn execute(
        &self,
        source: &Hostname,
        visible_ids: &BTreeSet<&str>,
    ) -> Result<BTreeMap<String, Hostname>, DomainError> {
        if visible_ids.is_empty() {
            return Ok(BTreeMap::new());
        }
        let publications = self.publications.list().await?;
        if !publications
            .iter()
            .any(|p| p.route_id.is_none() && &p.hostname == source)
        {
            return Ok(BTreeMap::new());
        }

        let routes = self.routes.list().await?;
        let enabled: BTreeMap<_, _> = routes.iter().filter(|r| r.enabled).map(|r| (r.id, r)).collect();
        let mut hosts = BTreeMap::new();
        for p in &publications {
            let Some(route) = p.route_id.and_then(|id| enabled.get(&id)) else {
                continue;
            };
            if route.hostname == p.hostname
                && let Some(id) = route
                    .app_id
                    .as_ref()
                    .filter(|id| visible_ids.contains(id.as_str()))
            {
                // Publication order is oldest first.
                hosts.entry(id.clone()).or_insert_with(|| p.hostname.clone());
            }
        }

        if hosts.len() < visible_ids.len()
            && let Some(settings) = self.settings.load().await?
        {
            // The full install list is required to detect name collisions, even
            // when only one of the apps involved is visible to this user.
            let automatic = app_addresses(
                &settings.scope,
                &self.apps.list().await?,
                &routes,
                &publications,
                self.laros_port,
            )?;
            for (host, address) in automatic {
                if visible_ids.contains(address.app_id.as_str()) {
                    hosts.entry(address.app_id.to_string()).or_insert(host);
                }
            }
        }
        Ok(hosts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::fakes::{Repo, app};
    use crate::cloudflare::app_address_tests::{CONFIRMED, enable, published};
    use lar_domain::cloudflare::AppAddressScope;

    #[tokio::test]
    async fn a_hidden_app_still_blocks_a_colliding_automatic_address() {
        let (w, chosen, _) = published("lar.example.com").await;
        enable(&w)
            .execute(&chosen, None, None, false, CONFIRMED)
            .await
            .unwrap();
        let scope = AppAddressScope::new(chosen.clone(), Hostname::parse("example.com").unwrap()).unwrap();
        let hidden = "x".repeat(63);
        let collision = scope.app_hostname(&hidden).unwrap();
        let visible = collision.as_str().strip_suffix("-lar.example.com").unwrap();
        let list = ListAppPublicHosts::new(
            w.addresses.clone(),
            w.publications.clone(),
            w.routes.clone(),
            Arc::new(Repo(vec![app(visible), app(&hidden), app("notes")])),
            3000,
        );
        let hosts = list
            .execute(&chosen, &BTreeSet::from([visible, "notes"]))
            .await
            .unwrap();
        assert_eq!(
            hosts,
            BTreeMap::from([("notes".into(), scope.app_hostname("notes").unwrap())])
        );
    }
}
