//! Identifies LarOS origins and hand-managed names in the app-address zone.

use std::collections::BTreeSet;
use std::net::IpAddr;

use super::{AppAddressScope, IngressRule, Publication};
use crate::gateway::Hostname;

/// Tests whether an HTTP ingress service reaches LarOS's own listener.
pub fn is_laros_origin(service: &str, http_port: u16, owned_ips: &[IpAddr]) -> bool {
    let Some((scheme, authority)) = service.trim().split_once("://") else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("http") {
        return false;
    }
    let authority = authority.strip_suffix('/').unwrap_or(authority);
    let (host, port) = if let Some(bracketed) = authority.strip_prefix('[') {
        let Some((host, suffix)) = bracketed.split_once(']') else {
            return false;
        };
        if host.parse::<std::net::Ipv6Addr>().is_err() {
            return false;
        }
        let port = if suffix.is_empty() {
            "80"
        } else if let Some(port) = suffix.strip_prefix(':') {
            port
        } else {
            return false;
        };
        (host, port)
    } else {
        authority.split_once(':').unwrap_or((authority, "80"))
    };
    http_port != 0
        && port.bytes().all(|byte| byte.is_ascii_digit())
        && port.parse::<u16>().ok() == Some(http_port)
        && (host.eq_ignore_ascii_case("localhost")
            || host.parse::<IpAddr>().is_ok_and(|ip| {
                let ip = ip.to_canonical();
                ip.is_loopback() || owned_ips.iter().any(|owned| owned.to_canonical() == ip)
            }))
}

/// Finds other hand-managed names in the zone that would lose their LarOS service.
pub fn unpublished_origin_names(
    scope: &AppAddressScope,
    rules: &[IngressRule],
    publications: &[Publication],
    http_port: u16,
    owned_ips: &[IpAddr],
) -> BTreeSet<String> {
    let published: BTreeSet<_> = publications.iter().map(|p| &p.hostname).collect();
    rules
        .iter()
        .filter(|rule| is_laros_origin(&rule.service, http_port, owned_ips))
        .filter_map(|rule| {
            let raw = rule.hostname.as_deref()?;
            if let Some(suffix) = raw.strip_prefix("*.") {
                let suffix = Hostname::parse(suffix).ok()?;
                // The requested wildcard itself may already exist and be reused.
                return (scope.contains(&suffix) && &suffix != scope.zone()).then(|| format!("*.{suffix}"));
            }
            let name = Hostname::parse(raw).ok()?;
            (scope.contains(&name) && &name != scope.laros_name() && !published.contains(&name))
                .then(|| name.to_string())
        })
        .collect()
}

/// Whether an exact named rule matches the chosen or requesting host.
pub fn names_host(rule: &IngressRule, host: &Hostname) -> bool {
    rule.hostname
        .as_deref()
        .and_then(|name| Hostname::parse(name).ok())
        .as_ref()
        == Some(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_own_addresses_and_http_default_port() {
        let owned = ["192.168.1.12".parse().unwrap(), "2001:db8::12".parse().unwrap()];
        for service in [
            "http://192.168.1.12",
            "http://192.168.1.12:80",
            "http://[2001:db8::12]",
            "http://[::ffff:192.168.1.12]:80",
            "http://127.0.0.1",
            "http://[::1]:80",
            "http://LOCALHOST:80/",
        ] {
            assert!(is_laros_origin(service, 80, &owned), "{service}");
        }
        assert!(is_laros_origin("http://192.168.1.12:3000", 3000, &owned));
        assert!(!is_laros_origin("http://192.168.1.12", 3000, &owned));
        for service in [
            "http://192.168.1.13:80",
            "http://192.168.1.12:8080",
            "https://192.168.1.12:80",
            "http://localhost:80/",
            "http://localhost:80/path",
            "http://127.0.0.1@192.168.1.13",
        ] {
            assert!(!is_laros_origin(service, 3000, &owned), "{service}");
        }
        assert!(!is_laros_origin("http://192.168.1.13:80", 80, &owned));
    }
}
