//! Checks whether the wildcard would take away a hand-managed LarOS name.

use std::collections::BTreeSet;
use std::net::IpAddr;

use super::{AppAddressScope, IngressRule, Publication};
use crate::gateway::{Hostname, Upstream};

/// Finds hand-managed names in the zone that reach LarOS without a publication.
pub fn unpublished_origin_names(
    scope: &AppAddressScope,
    rules: &[IngressRule],
    publications: &[Publication],
    origin: &str,
) -> BTreeSet<String> {
    let published: BTreeSet<_> = publications.iter().map(|p| &p.hostname).collect();
    rules
        .iter()
        .filter(|rule| same_origin(&rule.service, origin))
        .filter_map(|rule| {
            let raw = rule.hostname.as_deref()?;
            if let Some(suffix) = raw.strip_prefix("*.") {
                let suffix = Hostname::parse(suffix).ok()?;
                // The requested wildcard itself may already exist and be reused.
                return (scope.contains(&suffix) && &suffix != scope.zone()).then(|| format!("*.{suffix}"));
            }
            let name = Hostname::parse(raw).ok()?;
            (scope.contains(&name) && !published.contains(&name)).then(|| name.to_string())
        })
        .collect()
}

fn same_origin(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let (Ok(a), Ok(b)) = (Upstream::parse(a), Upstream::parse(b)) else {
        return false;
    };
    a == b || loopback_port(&a).is_some_and(|port| Some(port) == loopback_port(&b))
}

fn loopback_port(origin: &Upstream) -> Option<u16> {
    let authority = origin.authority();
    let (host, port) = authority.rsplit_once(':')?;
    let host = host.trim_matches(['[', ']']);
    if host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback()) {
        port.parse().ok()
    } else {
        None
    }
}
