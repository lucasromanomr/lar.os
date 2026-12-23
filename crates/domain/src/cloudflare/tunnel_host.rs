//! Pure classification of names arriving through a tunnel with app addresses on.

use std::collections::{BTreeMap, BTreeSet};

use super::{AppAddressScope, Publication};
use crate::DomainError;
use crate::apps::{AppId, InstalledApp, WebScheme};
use crate::gateway::{Hostname, Route};

/// The app and local HTTP port behind an automatic address. The gateway must
/// require sign-in and check app access for this variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppAddress {
    /// App authorization is based on this id.
    pub app_id: AppId,
    /// The address exposed through the tunnel.
    pub hostname: Hostname,
    /// The HTTP port to reach on 127.0.0.1.
    pub port: u16,
}

/// What a tunnel request can reach using the current stored configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TunnelHost {
    /// App addresses are off. Use the existing gateway behavior.
    Disabled,
    /// An enabled gateway route keeps its own target and gate.
    ExplicitRoute(Route),
    /// A publication of the LarOS interface.
    LarOS,
    /// An automatic app address, always gated.
    AppAddress(AppAddress),
    /// An unused or disabled name in the zone.
    UnknownInZone,
    /// The request contained a malformed host.
    InvalidHost,
    /// The name is outside the wildcard's zone. Use the existing gateway behavior.
    OutsideZone,
}

/// Parses a tunnel request's host, including an optional valid port.
pub fn parse_tunnel_host(raw: &str) -> Option<Hostname> {
    let name = match raw.rsplit_once(':') {
        Some((name, port)) => {
            if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) || port.parse::<u16>().ok()? == 0
            {
                return None;
            }
            name
        }
        None => raw,
    };
    if name.trim() != name || name.ends_with("..") {
        return None;
    }
    Hostname::parse(name).ok()
}

/// Classifies a parsed host with explicit routes first. Disabled names inside
/// the zone stay reserved, including when an app would otherwise claim them.
pub fn resolve_tunnel_host(
    host: &Hostname,
    scope: &AppAddressScope,
    routes: &[Route],
    publications: &[Publication],
    addresses: BTreeMap<Hostname, AppAddress>,
) -> TunnelHost {
    let route = routes.iter().find(|route| &route.hostname == host);
    if let Some(route) = route.filter(|route| route.enabled) {
        return TunnelHost::ExplicitRoute(route.clone());
    }
    if route.is_some() && scope.contains(host) {
        return TunnelHost::UnknownInZone;
    }
    if is_laros(host, publications) {
        return TunnelHost::LarOS;
    }
    if !scope.contains(host) {
        return TunnelHost::OutsideZone;
    }
    let mut addresses = addresses;
    addresses
        .remove(host)
        .map_or(TunnelHost::UnknownInZone, TunnelHost::AppAddress)
}

fn is_laros(host: &Hostname, publications: &[Publication]) -> bool {
    publications
        .iter()
        .any(|p| p.route_id.is_none() && &p.hostname == host)
}

/// The usable automatic addresses. A collision excludes every claimant.
/// Explicit route names and public LarOS names always take precedence.
pub fn app_addresses(
    scope: &AppAddressScope,
    apps: &[InstalledApp],
    routes: &[Route],
    publications: &[Publication],
    laros_port: u16,
) -> Result<BTreeMap<Hostname, AppAddress>, DomainError> {
    let reserved: BTreeSet<_> = routes
        .iter()
        .map(|r| &r.hostname)
        .chain(
            publications
                .iter()
                .filter(|p| p.route_id.is_none())
                .map(|p| &p.hostname),
        )
        .collect();
    let mut addresses = BTreeMap::new();
    for app in apps {
        let Some(port) = app.web_port.filter(|p| *p != 0 && *p != laros_port) else {
            continue;
        };
        if app.web_scheme != WebScheme::Http {
            continue;
        }
        let hostname = scope.app_hostname(app.id.as_str())?;
        if reserved.contains(&hostname) {
            continue;
        }
        addresses
            .entry(hostname.clone())
            .and_modify(|address| *address = None)
            .or_insert_with(|| {
                Some(AppAddress {
                    app_id: app.id.clone(),
                    hostname,
                    port,
                })
            });
    }
    Ok(addresses
        .into_iter()
        .filter_map(|(k, v)| v.map(|address| (k, address)))
        .collect())
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;

    fn installed(id: &str) -> InstalledApp {
        InstalledApp {
            id: AppId::parse(id).unwrap(),
            name: id.into(),
            icon: None,
            web_port: Some(8080),
            web_path: "/".into(),
            web_scheme: WebScheme::Http,
            source: crate::apps::AppSource::Custom,
            version: None,
            installed_at: SystemTime::UNIX_EPOCH,
            notes: Default::default(),
        }
    }

    #[test]
    fn a_short_id_matching_a_truncated_slug_with_hash_is_a_collision() {
        let scope = AppAddressScope::new(
            Hostname::parse("lar.example.com").unwrap(),
            Hostname::parse("example.com").unwrap(),
        )
        .unwrap();
        let long_id = "x".repeat(63);
        let hostname = scope.app_hostname(&long_id).unwrap();
        let short_id = hostname.as_str().strip_suffix("-lar.example.com").unwrap();
        assert_eq!(scope.app_hostname(short_id).unwrap(), hostname);
        for apps in [
            [installed(&long_id), installed(short_id), installed("notes")],
            [installed(short_id), installed(&long_id), installed("notes")],
        ] {
            let addresses = app_addresses(&scope, &apps, &[], &[], 3000).unwrap();
            assert!(!addresses.contains_key(&hostname));
            assert_eq!(addresses.len(), 1);
        }
    }
}
