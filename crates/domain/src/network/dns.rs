//! Which DNS servers the server itself asks: the router's (each connection's
//! own), a well-known public service, or the owner's own list.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use crate::DomainError;

/// Most servers a custom list may hold: the C library reads only the first three.
pub const MAX_CUSTOM_DNS: usize = 3;

/// Cloudflare's resolvers: two IPv4 addresses and one IPv6, three in all.
pub const CLOUDFLARE_DNS: [IpAddr; 3] = [
    IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)),
    IpAddr::V4(Ipv4Addr::new(1, 0, 0, 1)),
    IpAddr::V6(Ipv6Addr::new(0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1111)),
];

/// Google Public DNS: two IPv4 addresses and one IPv6.
pub const GOOGLE_DNS: [IpAddr; 3] = [
    IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)),
    IpAddr::V4(Ipv4Addr::new(8, 8, 4, 4)),
    IpAddr::V6(Ipv6Addr::new(0x2001, 0x4860, 0x4860, 0, 0, 0, 0, 0x8888)),
];

/// Where the servers come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DnsProvider {
    /// Whatever each connection gets (usually the router, through DHCP).
    Router,
    Cloudflare,
    Google,
    Custom,
}

/// A validated choice of DNS servers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnsChoice {
    provider: DnsProvider,
    servers: Vec<IpAddr>,
}

impl DnsChoice {
    /// The choice for `provider`; `custom` is read only for [`DnsProvider::Custom`].
    /// A custom list keeps its order, drops repeats and must hold 1 to
    /// [`MAX_CUSTOM_DNS`] usable unicast addresses.
    pub fn new(provider: DnsProvider, custom: &[IpAddr]) -> Result<Self, DomainError> {
        let servers = match provider {
            DnsProvider::Router => Vec::new(),
            DnsProvider::Cloudflare => CLOUDFLARE_DNS.to_vec(),
            DnsProvider::Google => GOOGLE_DNS.to_vec(),
            DnsProvider::Custom => custom_list(custom)?,
        };
        Ok(Self { provider, servers })
    }

    /// Names the servers a machine is set to: a preset when they are exactly
    /// its servers (in any order), the router when there are none, else custom.
    pub fn from_servers(servers: Vec<IpAddr>) -> Self {
        let same =
            |preset: &[IpAddr]| servers.len() == preset.len() && preset.iter().all(|s| servers.contains(s));
        let provider = if servers.is_empty() {
            DnsProvider::Router
        } else if same(&CLOUDFLARE_DNS) {
            DnsProvider::Cloudflare
        } else if same(&GOOGLE_DNS) {
            DnsProvider::Google
        } else {
            DnsProvider::Custom
        };
        Self { provider, servers }
    }

    pub fn provider(&self) -> DnsProvider {
        self.provider
    }

    /// The servers to set; empty means "each connection's own".
    pub fn servers(&self) -> &[IpAddr] {
        &self.servers
    }
}

fn custom_list(custom: &[IpAddr]) -> Result<Vec<IpAddr>, DomainError> {
    let mut servers: Vec<IpAddr> = Vec::new();
    for &ip in custom {
        if !usable(ip) {
            return Err(
                DomainError::invalid("dns_server_invalid", format!("{ip} cannot be a DNS server"))
                    .with("server", ip),
            );
        }
        if !servers.contains(&ip) {
            servers.push(ip);
        }
    }
    if servers.is_empty() || servers.len() > MAX_CUSTOM_DNS {
        return Err(DomainError::invalid(
            "dns_server_count",
            format!("give 1 to {MAX_CUSTOM_DNS} DNS servers"),
        )
        .with("max", MAX_CUSTOM_DNS));
    }
    Ok(servers)
}

/// A unicast address a resolver can live at. Loopback is fine: a DNS app on
/// this server (Pi-hole, AdGuard Home) answers there.
fn usable(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => !(v4.is_unspecified() || v4.is_multicast() || v4.is_broadcast()),
        IpAddr::V6(v6) => !(v6.is_unspecified() || v6.is_multicast()),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn presets_and_router_carry_their_servers() {
        assert!(
            DnsChoice::new(DnsProvider::Router, &[ip("9.9.9.9")])
                .unwrap()
                .servers()
                .is_empty()
        );
        assert_eq!(
            DnsChoice::new(DnsProvider::Google, &[]).unwrap().servers(),
            GOOGLE_DNS
        );
    }

    #[test]
    fn a_custom_list_keeps_order_and_drops_repeats() {
        let c = DnsChoice::new(
            DnsProvider::Custom,
            &[ip("192.168.8.2"), ip("9.9.9.9"), ip("192.168.8.2")],
        )
        .unwrap();
        assert_eq!(c.servers(), [ip("192.168.8.2"), ip("9.9.9.9")]);
        assert!(DnsChoice::new(DnsProvider::Custom, &[ip("127.0.0.1")]).is_ok());
    }

    #[test]
    fn refuses_empty_long_or_unusable_lists() {
        let e = DnsChoice::new(DnsProvider::Custom, &[]).unwrap_err();
        assert_eq!(e.code(), Some("dns_server_count"));
        let four = [ip("1.1.1.1"), ip("8.8.8.8"), ip("9.9.9.9"), ip("4.4.4.4")];
        assert_eq!(
            DnsChoice::new(DnsProvider::Custom, &four).unwrap_err().code(),
            Some("dns_server_count")
        );
        for bad in ["0.0.0.0", "255.255.255.255", "224.0.0.1", "::", "ff02::1"] {
            let e = DnsChoice::new(DnsProvider::Custom, &[ip(bad)]).unwrap_err();
            assert_eq!(e.code(), Some("dns_server_invalid"), "{bad}");
        }
    }

    #[test]
    fn names_what_the_machine_uses() {
        assert_eq!(
            DnsChoice::from_servers(Vec::new()).provider(),
            DnsProvider::Router
        );
        let mut cf = CLOUDFLARE_DNS.to_vec();
        cf.reverse();
        assert_eq!(DnsChoice::from_servers(cf).provider(), DnsProvider::Cloudflare);
        assert_eq!(
            DnsChoice::from_servers(vec![ip("1.1.1.1")]).provider(),
            DnsProvider::Custom
        );
    }
}
