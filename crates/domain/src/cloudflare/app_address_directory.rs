//! Assigns local app addresses in a single deterministic pass over a snapshot.

use std::collections::{BTreeMap, BTreeSet};

use super::{AppAddress, AppAddressLabel, AppAddressPreference, AppAddressScope, Publication};
use crate::DomainError;
use crate::apps::{AppId, InstalledApp, WebScheme};
use crate::gateway::{Hostname, Route};

/// The action offered for an installed app's address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppAddressState {
    /// LarOS serves the address behind its gate.
    Active,
    /// The address or whole feature is off, or no name can be assigned.
    Off,
    /// There is no usable HTTP port.
    NoWebPage,
    /// The app uses HTTPS on its own port.
    HttpsOnly,
    /// A hand-made Cloudflare rule bypasses the LarOS gateway.
    HandMade,
    /// An enabled explicit publication takes precedence.
    Published,
}

/// Why an app has no LarOS address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppAddressReason {
    /// The wildcard is off.
    FeatureOff,
    /// The app address is off.
    Disabled,
    /// No usable HTTP port.
    NoWebPage,
    /// The upstream speaks HTTPS.
    HttpsOnly,
    /// The address collides with another name.
    Conflict,
}

/// How an installed app is reachable through the tunnel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppAddressEntry {
    /// Current address state.
    pub state: AppAddressState,
    /// Effective name, if any.
    pub hostname: Option<Hostname>,
    /// Whether the effective address uses the custom name.
    pub custom: bool,
    /// Saved label, including one that has become invalid.
    pub label: Option<String>,
    /// Name that can be used without a custom label.
    pub automatic_hostname: Option<Hostname>,
    /// Why an app has no usable address.
    pub reason: Option<AppAddressReason>,
    /// Saved label ignored because it is invalid in the current scope.
    pub ignored_label: Option<String>,
}

/// Both directions of the app-address lookup.
#[derive(Debug, Default)]
pub struct AppAddressDirectory {
    /// Active gated wildcard addresses by host, including explicit publications' alternate names.
    pub hosts: BTreeMap<Hostname, AppAddress>,
    /// Installed apps and their effective address states, including explicit publications.
    pub entries: BTreeMap<AppId, AppAddressEntry>,
    // Reserve automatic candidates even for apps that are off or have a custom name.
    automatic: BTreeMap<Hostname, BTreeSet<AppId>>,
    custom: BTreeMap<Hostname, BTreeSet<AppId>>,
}

impl AppAddressDirectory {
    /// Checks whether another app reserves this candidate in either direction.
    pub fn reserved_by_other(&self, host: &Hostname, app: &AppId) -> bool {
        if let Some(owners) = self.custom.get(host) {
            return owners.iter().any(|owner| owner != app);
        }
        self.automatic
            .get(host)
            .is_some_and(|ids| ids.iter().any(|id| id != app))
    }
}

/// HTTP origin port that can be reached without looping through LarOS.
pub fn app_http_port(app: &InstalledApp, laros_port: u16) -> Option<u16> {
    app.web_port
        .filter(|p| *p != 0 && *p != laros_port && app.web_scheme == WebScheme::Http)
}

/// Resolves the whole directory, giving valid custom claims priority over automatic candidates.
pub fn app_address_directory(
    scope: Option<&AppAddressScope>,
    apps: &[InstalledApp],
    routes: &[Route],
    publications: &[Publication],
    names: &BTreeMap<AppId, AppAddressPreference>,
    laros_port: u16,
) -> Result<AppAddressDirectory, DomainError> {
    let reserved: BTreeSet<_> = routes
        .iter()
        .map(|r| &r.hostname)
        .chain(publications.iter().map(|p| &p.hostname))
        .chain(scope.map(AppAddressScope::laros_name))
        .collect();
    let published = published_hosts(routes, publications);
    let mut directory = AppAddressDirectory::default();
    let mut candidates = BTreeMap::new();
    if let Some(scope) = scope {
        candidates = assign_candidates(scope, apps, names, &mut directory)?;
    }
    for app in apps {
        let saved = names.get(&app.id);
        let candidate = candidates.remove(&app.id).unwrap_or_default();
        let automatic = candidate.automatic.filter(|host| {
            !reserved.contains(host)
                && directory
                    .custom
                    .get(host)
                    .is_none_or(|owners| owners.len() == 1 && owners.contains(&app.id))
                && directory.automatic.get(host).is_some_and(|ids| ids.len() == 1)
        });
        let custom = candidate.custom.filter(|host| {
            !reserved.contains(host) && directory.custom.get(host).is_some_and(|owners| owners.len() == 1)
        });
        let port = app_http_port(app, laros_port);
        let mut entry = app_entry(app, saved, scope.is_some(), custom, automatic, port);
        if let (Some(port), Some(hostname)) = (port, entry.hostname.as_ref()) {
            directory.hosts.insert(
                hostname.clone(),
                AppAddress {
                    app_id: app.id.clone(),
                    hostname: hostname.clone(),
                    port,
                },
            );
        }
        if let Some(host) = published.get(app.id.as_str()) {
            entry.state = AppAddressState::Published;
            entry.hostname = Some((*host).clone());
            entry.custom = false;
            entry.reason = None;
        }
        directory.entries.insert(app.id.clone(), entry);
    }
    Ok(directory)
}

#[derive(Default)]
struct Candidates {
    custom: Option<Hostname>,
    automatic: Option<Hostname>,
}

fn assign_candidates(
    scope: &AppAddressScope,
    apps: &[InstalledApp],
    names: &BTreeMap<AppId, AppAddressPreference>,
    directory: &mut AppAddressDirectory,
) -> Result<BTreeMap<AppId, Candidates>, DomainError> {
    let mut candidates = BTreeMap::new();
    for app in apps {
        let custom = names
            .get(&app.id)
            .and_then(|p| p.label.as_deref())
            .and_then(|raw| AppAddressLabel::parse(raw, scope).ok())
            .map(|label| label.hostname(scope))
            .transpose()?;
        if let Some(host) = &custom {
            directory
                .custom
                .entry(host.clone())
                .or_default()
                .insert(app.id.clone());
        }
        candidates.insert(
            app.id.clone(),
            Candidates {
                custom,
                automatic: None,
            },
        );
    }
    for (id, candidate) in &mut candidates {
        let preferred = scope.app_hostname(id.as_str())?;
        let host = if directory
            .custom
            .get(&preferred)
            .is_some_and(|owners| owners.iter().any(|owner| owner != id))
        {
            scope.hashed_hostname(id.as_str())?
        } else {
            preferred.clone()
        };
        directory
            .automatic
            .entry(preferred.clone())
            .or_default()
            .insert(id.clone());
        if host != preferred {
            directory
                .automatic
                .entry(host.clone())
                .or_default()
                .insert(id.clone());
        }
        candidate.automatic = Some(host);
    }
    Ok(candidates)
}

fn app_entry(
    app: &InstalledApp,
    saved: Option<&AppAddressPreference>,
    enabled: bool,
    custom: Option<Hostname>,
    automatic: Option<Hostname>,
    port: Option<u16>,
) -> AppAddressEntry {
    use AppAddressReason as Reason;
    use AppAddressState as State;
    let label = saved.and_then(|p| p.label.clone());
    let ignored_label = label.clone().filter(|_| enabled && custom.is_none());
    let (state, reason) = match (port, app.web_port, app.web_scheme) {
        (None, Some(port), WebScheme::Https) if port != 0 => (State::HttpsOnly, Some(Reason::HttpsOnly)),
        (None, _, _) => (State::NoWebPage, Some(Reason::NoWebPage)),
        _ if !enabled => (State::Off, Some(Reason::FeatureOff)),
        _ if saved.is_some_and(|p| !p.enabled) => (State::Off, Some(Reason::Disabled)),
        _ if custom.is_none() && automatic.is_none() => (State::Off, Some(Reason::Conflict)),
        _ => (State::Active, None),
    };
    AppAddressEntry {
        state,
        custom: state == State::Active && custom.is_some(),
        hostname: (state == State::Active)
            .then(|| custom.or_else(|| automatic.clone()))
            .flatten(),
        label,
        automatic_hostname: automatic,
        reason,
        ignored_label,
    }
}

fn published_hosts<'a>(routes: &[Route], publications: &'a [Publication]) -> BTreeMap<String, &'a Hostname> {
    let routes: BTreeMap<_, _> = routes.iter().filter(|r| r.enabled).map(|r| (r.id, r)).collect();
    let mut hosts = BTreeMap::new();
    // Publications are stored oldest first, so repeated publications have a stable primary name.
    for published in publications {
        if let Some(route) = published.route_id.and_then(|id| routes.get(&id))
            && published.hostname == route.hostname
            && let Some(app) = &route.app_id
        {
            hosts.entry(app.clone()).or_insert(&published.hostname);
        }
    }
    hosts
}

#[cfg(test)]
mod tests;
