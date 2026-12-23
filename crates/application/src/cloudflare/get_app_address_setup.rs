//! Read-only suggestions for the setup offered after connecting Cloudflare.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::cloudflare::{
    AppAddressScope, IngressRule, Publication, PublicationStore, Zone, is_laros_origin, zone_for,
};
use lar_domain::gateway::Hostname;

use super::AppAddressTunnel;

/// What setup would do to the proposed LarOS name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupName {
    /// The name is already a LarOS publication.
    Published(Hostname),
    /// The name would be adopted and its current origin would change.
    HandMade {
        /// The name configured in the dashboard.
        name: Hostname,
        /// The current LarOS origin.
        service: String,
    },
    /// The name must be published as part of activation.
    New(Hostname),
}

/// The proposal for one visible DNS zone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupZone {
    /// The Cloudflare zone name.
    pub zone: String,
    /// No proposal when the zone cannot hold app addresses.
    pub proposal: Option<SetupName>,
}

/// Prerequisites and current suggestions for setup.
#[derive(Debug, PartialEq, Eq)]
pub struct AppAddressSetup {
    /// A tunnel must be saved before discovery.
    pub missing_tunnel: bool,
    /// No usable Cloudflare credential is available for discovery.
    pub missing_token: bool,
    /// The visible zones, including any unsupported zone.
    pub zones: Vec<SetupZone>,
}

/// Suggests a LarOS name for each DNS zone without creating anything.
#[derive(Clone)]
pub struct GetAppAddressSetup {
    remote: AppAddressTunnel,
    publications: Arc<dyn PublicationStore>,
}

impl GetAppAddressSetup {
    /// Reuses the same credentials, ingress and publication stores as activation.
    pub fn new(remote: AppAddressTunnel, publications: Arc<dyn PublicationStore>) -> Self {
        Self { remote, publications }
    }

    /// Waits for a saved tunnel and a usable credential before remote discovery.
    pub async fn execute(&self) -> Result<AppAddressSetup, DomainError> {
        let remote = &self.remote;
        let token = remote.discovery_token().await?;
        let tunnel = remote.tunnels.load().await?;
        let mut setup = AppAddressSetup {
            missing_tunnel: tunnel.is_none(),
            missing_token: token.is_none(),
            zones: Vec::new(),
        };
        let (Some(token), Some(tunnel)) = (token, tunnel) else {
            return Ok(setup);
        };
        let zones = remote.api.setup_zones(&token).await?;
        if zones.is_empty() {
            return Ok(setup);
        }
        let publications = self.publications.list().await?;
        let rules = remote.api.ingress(&token, &tunnel).await?;
        let ips = remote.network.addresses()?;
        setup.zones = zones
            .iter()
            .map(|zone| SetupZone {
                zone: zone.name.clone(),
                proposal: propose(zone, &zones, &publications, &rules, remote.http_port(), &ips),
            })
            .collect();
        Ok(setup)
    }
}

fn propose(
    zone: &Zone,
    zones: &[Zone],
    publications: &[Publication],
    rules: &[IngressRule],
    port: u16,
    ips: &[std::net::IpAddr],
) -> Option<SetupName> {
    let zone_name = Hostname::parse(&zone.name).ok()?;
    let fallback = Hostname::parse(&format!("laros.{zone_name}")).ok()?;
    let eligible = |host: &Hostname| AppAddressScope::new(host.clone(), zone_name.clone()).is_ok();
    if !eligible(&fallback) {
        return None;
    }
    if let Some(publication) = publications
        .iter()
        .find(|p| p.zone_id == zone.id && p.route_id.is_none() && eligible(&p.hostname))
    {
        return Some(SetupName::Published(publication.hostname.clone()));
    }
    let manual = rules.iter().find_map(|rule| {
        let name = Hostname::parse(rule.hostname.as_deref()?).ok()?;
        if zone_for(name.as_str(), zones)? != zone
            || !eligible(&name)
            || publications.iter().any(|p| p.hostname == name)
            || !is_laros_origin(&rule.service, port, ips)
        {
            return None;
        }
        Some(SetupName::HandMade {
            name,
            service: rule.service.clone(),
        })
    });
    manual.or(Some(SetupName::New(fallback)))
}

impl std::fmt::Debug for GetAppAddressSetup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GetAppAddressSetup").finish_non_exhaustive()
    }
}
