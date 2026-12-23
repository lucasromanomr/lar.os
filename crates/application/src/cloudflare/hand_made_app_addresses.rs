//! Recognizes direct Cloudflare rules for display without changing the tunnel.

use std::collections::{BTreeMap, BTreeSet};

use lar_domain::DomainError;
use lar_domain::apps::{AppId, InstalledApp, WebScheme};
use lar_domain::cloudflare::{AppAddressSnapshot, IngressRule, is_laros_origin};
use lar_domain::gateway::Hostname;

use super::AppAddressTunnel;

pub(super) async fn ingress(remote: &AppAddressTunnel) -> Result<Option<Vec<IngressRule>>, DomainError> {
    let Some(tunnel) = remote.tunnels.load().await? else {
        return Ok(Some(Vec::new()));
    };
    let Some(token) = remote.tokens.token().await? else {
        return Ok(None);
    };
    remote.api.ingress(&token, &tunnel).await.map(Some)
}

pub(super) fn direct_hosts(
    snapshot: &AppAddressSnapshot,
    rules: &[IngressRule],
    ips: &[std::net::IpAddr],
    laros_port: u16,
) -> BTreeMap<AppId, Vec<Hostname>> {
    let mut hosts: BTreeMap<AppId, Vec<Hostname>> = BTreeMap::new();
    let mut seen_hosts = BTreeSet::new();
    for rule in rules {
        let Some(host) = rule
            .hostname
            .as_deref()
            .and_then(|name| Hostname::parse(name).ok())
        else {
            continue;
        };
        if !seen_hosts.insert(host.clone())
            || snapshot.publications.iter().any(|p| p.hostname == host)
            || snapshot.routes.iter().any(|route| route.hostname == host)
        {
            continue;
        }
        let mut matching = snapshot
            .apps
            .iter()
            .filter(|app| reaches_app(app, rule, ips, laros_port));
        // A shared port cannot identify which installed app the rule belongs to.
        if let Some(app) = matching.next()
            && matching.next().is_none()
        {
            hosts.entry(app.id.clone()).or_default().push(host);
        }
    }
    hosts
}

fn reaches_app(app: &InstalledApp, rule: &IngressRule, ips: &[std::net::IpAddr], laros_port: u16) -> bool {
    let Some(port) = app.web_port.filter(|p| *p != 0 && *p != laros_port) else {
        return false;
    };
    match app.web_scheme {
        WebScheme::Http => is_laros_origin(&rule.service, port, ips),
        WebScheme::Https => rule.service.strip_prefix("https://").is_some_and(|origin| {
            // The same local-address validation applies with the HTTPS default port.
            let authority = origin.trim_end_matches('/');
            let explicit_port = authority
                .rsplit_once(':')
                .is_some_and(|(_, p)| p.parse::<u16>().is_ok());
            let authority = if explicit_port {
                authority.to_owned()
            } else {
                format!("{authority}:443")
            };
            is_laros_origin(&format!("http://{authority}"), port, ips)
        }),
    }
}

#[cfg(test)]
mod tests;
