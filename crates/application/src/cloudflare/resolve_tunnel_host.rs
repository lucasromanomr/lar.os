//! Read the same routing snapshot for the gateway, app entry and address settings.

use std::{
    fmt,
    sync::{Arc, Mutex, PoisonError},
};

use lar_domain::DomainError;
use lar_domain::cloudflare::{
    AppAddressDirectory, AppAddressNames, AppAddressSnapshot, TunnelHost, parse_tunnel_host,
    resolve_tunnel_host,
};
use lar_domain::gateway::{Hostname, Route};

/// Opens one consistent view of the installed apps, preferences and tunnel routing.
#[derive(Clone)]
pub struct ResolveTunnelHost {
    names: Arc<dyn AppAddressNames>,
    port: u16,
    cache: Arc<Mutex<Option<Arc<TunnelAddressView>>>>,
}

impl fmt::Debug for ResolveTunnelHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResolveTunnelHost").finish_non_exhaustive()
    }
}

/// Request-local data for all decisions about app hostnames.
#[derive(Debug)]
pub struct TunnelAddressView {
    /// Routing inputs at the revision read for this request.
    pub snapshot: AppAddressSnapshot,
    /// Both directions of the app address mapping.
    pub directory: AppAddressDirectory,
}

impl ResolveTunnelHost {
    /// Uses the installed apps from a snapshot and the LarOS port to avoid proxy loops.
    pub fn new(names: Arc<dyn AppAddressNames>, port: u16) -> Self {
        Self {
            names,
            port,
            cache: Arc::default(),
        }
    }

    /// Reads a fresh snapshot for settings and any display fields outside the routing revision.
    pub async fn read_fresh_view(&self) -> Result<TunnelAddressView, DomainError> {
        let snapshot = self.names.snapshot().await?;
        let directory = snapshot.directory(self.port)?;
        Ok(TunnelAddressView { snapshot, directory })
    }

    /// Reuses the last committed routing view for the gateway and public open links.
    pub async fn cached_routing_view(&self) -> Result<Arc<TunnelAddressView>, DomainError> {
        // SQLite tracks scope (LarOS name, zone, zone id, tunnel id), app id/port/scheme,
        // route id/host/target/gate/app/enabled, publication id/host/zone id/route id,
        // and preference app id/label/enabled. Display metadata needs a fresh view.
        let revision = self.names.revision().await?;
        {
            let cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(view) = cache.as_ref().filter(|view| view.snapshot.revision == revision) {
                return Ok(Arc::clone(view));
            }
        }

        let view = Arc::new(self.read_fresh_view().await?);
        // A concurrent rebuild may already have published this revision or a newer one.
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(current) = cache
            .as_ref()
            .filter(|current| current.snapshot.revision >= view.snapshot.revision)
        {
            return Ok(Arc::clone(current));
        }
        let previous = cache.replace(Arc::clone(&view));
        drop(cache);
        drop(previous);
        Ok(view)
    }

    /// Classifies a host against a fresh view for one-off checks.
    pub async fn execute(&self, raw_host: &str) -> Result<TunnelHost, DomainError> {
        let view = self.read_fresh_view().await?;
        if view.snapshot.settings.is_none() {
            return Ok(TunnelHost::Disabled);
        }
        Ok(parse_tunnel_host(raw_host).map_or(TunnelHost::InvalidHost, |host| view.resolve(&host)))
    }
}

impl TunnelAddressView {
    /// Resolves a validated host without further reads.
    pub fn resolve(&self, host: &Hostname) -> TunnelHost {
        let Some(settings) = &self.snapshot.settings else {
            return TunnelHost::Disabled;
        };
        resolve_tunnel_host(
            host,
            &settings.scope,
            &self.snapshot.routes,
            &self.snapshot.publications,
            &self.directory.hosts,
        )
    }

    /// Whether this route is a gated publication in the selected zone.
    pub fn is_published_gate(&self, route: &Route) -> bool {
        let Some(settings) = &self.snapshot.settings else {
            return false;
        };
        route.enabled
            && route.gate
            && settings.scope.contains(&route.hostname)
            && self.snapshot.publications.iter().any(|p| {
                p.route_id == Some(route.id) && p.hostname == route.hostname && p.zone_id == settings.zone_id
            })
    }
}
