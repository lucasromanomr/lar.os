//! The names and IP addresses this machine answers to, so the web UI can tell a saved address
//! that points at this server (and rewrite it to the address the browser is using) from one
//! that points elsewhere (the router, an outside site).

use std::net::IpAddr;

/// Every name and address of this server, as the UI matches them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerAddresses {
    /// The kernel's host name, as is.
    pub hostname: String,
    /// Lower-case names, without duplicates: the host name, `<hostname>.local` (mDNS) and the
    /// Tailscale MagicDNS name when Tailscale is connected.
    pub names: Vec<String>,
    /// Interface addresses, sorted and without duplicates; never loopback.
    pub ips: Vec<IpAddr>,
}

impl ServerAddresses {
    /// Builds the list from what the machine reports. `magic_dns` is the `*.ts.net` name, only
    /// when Tailscale is connected; a trailing dot is dropped.
    pub fn new(hostname: &str, ips: impl IntoIterator<Item = IpAddr>, magic_dns: Option<&str>) -> Self {
        let hostname = hostname.trim().to_owned();
        let short = hostname.trim_end_matches('.').to_ascii_lowercase();
        let mut names = Vec::new();
        if !short.is_empty() {
            let mdns = if short.ends_with(".local") {
                short.clone()
            } else {
                format!("{short}.local")
            };
            names.extend([short, mdns]);
        }
        names.extend(
            magic_dns
                .map(|n| n.trim().trim_end_matches('.').to_ascii_lowercase())
                .filter(|n| !n.is_empty()),
        );
        let mut seen = Vec::with_capacity(names.len());
        names.retain(|n| {
            let fresh = !seen.contains(n);
            seen.push(n.clone());
            fresh
        });
        let mut ips: Vec<IpAddr> = ips.into_iter().filter(|ip| !ip.is_loopback()).collect();
        ips.sort();
        ips.dedup();
        Self { hostname, names, ips }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn lists_host_name_mdns_and_magic_dns() {
        let a = ServerAddresses::new("LarPi\n", [], Some("larpi.tail1.ts.net."));
        assert_eq!(a.hostname, "LarPi");
        assert_eq!(a.names, ["larpi", "larpi.local", "larpi.tail1.ts.net"]);
    }

    #[test]
    fn no_duplicate_local_name_and_no_empty_names() {
        let a = ServerAddresses::new("pi.local", [], Some(" "));
        assert_eq!(a.names, ["pi.local"]);
        assert!(ServerAddresses::new("", [], None).names.is_empty());
    }

    #[test]
    fn drops_loopback_and_duplicates_and_sorts() {
        let a = ServerAddresses::new(
            "pi",
            [
                ip("192.168.8.181"),
                ip("127.0.0.1"),
                ip("::1"),
                ip("100.101.102.103"),
                ip("192.168.8.181"),
                ip("fd7a:115c:a1e0::1"),
            ],
            None,
        );
        assert_eq!(
            a.ips,
            [
                ip("100.101.102.103"),
                ip("192.168.8.181"),
                ip("fd7a:115c:a1e0::1")
            ]
        );
    }
}
