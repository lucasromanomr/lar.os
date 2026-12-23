//! Use case: determine what a host reached through the tunnel may serve.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::AppRepository;
use lar_domain::cloudflare::{
    AppAddressScope, AppAddressStore, PublicationStore, TunnelHost, app_addresses, parse_tunnel_host,
    resolve_tunnel_host,
};
use lar_domain::gateway::{Hostname, Route, RouteRepository};

/// Resolves trusted tunnel traffic from stored configuration, without changing
/// dispatch. The gateway must call this only for requests verified as tunnel traffic.
#[derive(Clone)]
pub struct ResolveTunnelHost {
    settings: Arc<dyn AppAddressStore>,
    publications: Arc<dyn PublicationStore>,
    routes: Arc<dyn RouteRepository>,
    apps: Arc<dyn AppRepository>,
    laros_port: u16,
}

impl std::fmt::Debug for ResolveTunnelHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResolveTunnelHost").finish_non_exhaustive()
    }
}

impl ResolveTunnelHost {
    /// Uses stored app records so resolution needs neither Docker nor a Cloudflare call.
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

    /// Classifies the request host. Store errors propagate so the gateway can fail closed.
    pub async fn execute(&self, raw_host: &str) -> Result<TunnelHost, DomainError> {
        let Some(scope) = self.scope().await? else {
            return Ok(TunnelHost::Disabled);
        };
        let Some(host) = parse_tunnel_host(raw_host) else {
            return Ok(TunnelHost::InvalidHost);
        };
        self.resolve(&scope, &host).await
    }

    /// Reads the active scope once so a request can use it for all its checks.
    pub async fn scope(&self) -> Result<Option<AppAddressScope>, DomainError> {
        Ok(self.settings.load().await?.map(|settings| settings.scope))
    }

    /// Resolves a validated host using the request's active scope.
    pub async fn resolve(&self, scope: &AppAddressScope, host: &Hostname) -> Result<TunnelHost, DomainError> {
        if let Some(route) = self.routes.find_enabled(host).await? {
            return Ok(TunnelHost::ExplicitRoute(route));
        }

        let publications = self.publications.list().await?;
        let routes = if scope.contains(host) {
            self.routes.list().await?
        } else {
            Vec::new()
        };
        // Only candidate names need an installed-app scan. Read fresh rows so
        // installs, removals and setting changes are visible on the next request.
        let addresses = if scope.may_name_app(host) {
            app_addresses(
                scope,
                &self.apps.list().await?,
                &routes,
                &publications,
                self.laros_port,
            )?
        } else {
            Default::default()
        };
        Ok(resolve_tunnel_host(
            host,
            scope,
            &routes,
            &publications,
            addresses,
        ))
    }

    /// Whether an enabled gated route was explicitly published in the active zone.
    pub async fn is_published_gate(
        &self,
        scope: &AppAddressScope,
        route: &Route,
    ) -> Result<bool, DomainError> {
        if !route.enabled || !route.gate || !scope.contains(&route.hostname) {
            return Ok(false);
        }
        let publications = self.publications.list().await?;
        let Some(chosen) = publications
            .iter()
            .find(|p| p.route_id.is_none() && &p.hostname == scope.laros_name())
        else {
            return Ok(false);
        };
        Ok(publications.iter().any(|p| {
            p.route_id == Some(route.id) && p.hostname == route.hostname && p.zone_id == chosen.zone_id
        }))
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::gateway::{Hostname, NewRoute, RouteChange, Upstream};

    use super::*;
    use crate::apps::fakes::{Repo, app};
    use crate::cloudflare::app_address_tests::{CONFIRMED, disable, enable, published};

    #[tokio::test]
    async fn applies_tunnel_precedence_and_fails_closed_inside_the_zone() {
        let (w, chosen, _) = published("lar.example.com").await;
        let resolve = ResolveTunnelHost::new(
            w.addresses.clone(),
            w.publications.clone(),
            w.routes.clone(),
            Arc::new(Repo(vec![app("notes")])),
            3000,
        );
        assert_eq!(resolve.execute("bad_host").await.unwrap(), TunnelHost::Disabled);
        enable(&w)
            .execute(&chosen, None, None, false, CONFIRMED)
            .await
            .unwrap();

        for (host, expected) in [
            ("lar.example.com", TunnelHost::LarOS),
            ("unknown.example.com", TunnelHost::UnknownInZone),
            ("deep.unknown.example.com", TunnelHost::UnknownInZone),
            ("badexample.com", TunnelHost::OutsideZone),
            ("bad_host.example.com", TunnelHost::InvalidHost),
            ("", TunnelHost::InvalidHost),
            ("lar.example.com:", TunnelHost::InvalidHost),
        ] {
            assert_eq!(resolve.execute(host).await.unwrap(), expected, "{host}");
        }

        let app_host = "notes-lar.example.com";
        assert!(
            matches!(resolve.execute("Notes-Lar.Example.com:443").await.unwrap(),
                TunnelHost::AppAddress(address) if address.app_id.as_str() == "notes" && address.port == 8080
            )
        );
        let route = w
            .routes
            .insert(NewRoute {
                hostname: Hostname::parse(app_host).unwrap(),
                target: Upstream::parse("http://127.0.0.1:9090").unwrap(),
                gate: true,
                app_id: None,
            })
            .await
            .unwrap();
        assert_eq!(
            resolve.execute(app_host).await.unwrap(),
            TunnelHost::ExplicitRoute(route.clone())
        );
        w.routes
            .update(
                route.id,
                RouteChange {
                    enabled: Some(false),
                    ..RouteChange::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(
            resolve.execute(app_host).await.unwrap(),
            TunnelHost::UnknownInZone
        );
        w.routes.delete(route.id).await.unwrap();
        assert!(matches!(
            resolve.execute(app_host).await.unwrap(),
            TunnelHost::AppAddress(_)
        ));
        disable(&w).execute(false).await.unwrap();
        assert_eq!(resolve.execute(app_host).await.unwrap(), TunnelHost::Disabled);
    }
}
