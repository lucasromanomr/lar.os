use std::fmt;
use std::net::{IpAddr, Ipv6Addr};

/// The network a client signs in from, as attempt limits count it: one IPv4 address, or
/// the /64 of an IPv6 address, since one home or phone holds a whole /64 to pick from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClientNetwork(IpAddr);

impl ClientNetwork {
    /// The network `client` belongs to. An IPv4 address written as IPv6 counts as IPv4.
    pub fn of(client: IpAddr) -> Self {
        Self(match client.to_canonical() {
            IpAddr::V6(ip) => IpAddr::V6(Ipv6Addr::from_bits(ip.to_bits() & (u128::MAX << 64))),
            v4 => v4,
        })
    }

    /// Whether the client is near the server: this machine, a private or link-local network,
    /// or the shared range VPNs such as Tailscale use. Everything else is the internet.
    pub fn is_local(&self) -> bool {
        match self.0 {
            IpAddr::V4(ip) => {
                let [a, b, ..] = ip.octets();
                ip.is_loopback() || ip.is_private() || ip.is_link_local() || (a == 100 && b & 0xc0 == 64)
            }
            // The /64 of `::1` is `::`, which no visitor can come from.
            IpAddr::V6(ip) => ip.is_unspecified() || ip.is_unique_local() || ip.is_unicast_link_local(),
        }
    }
}

impl fmt::Display for ClientNetwork {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            IpAddr::V4(ip) => ip.fmt(f),
            IpAddr::V6(ip) => write!(f, "{ip}/64"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network(raw: &str) -> ClientNetwork {
        ClientNetwork::of(raw.parse().unwrap())
    }

    #[test]
    fn one_ipv6_connection_is_one_network() {
        assert_eq!(network("2001:db8:1:2::1"), network("2001:db8:1:2:ffff::9"));
        assert_ne!(network("2001:db8:1:2::1"), network("2001:db8:1:3::1"));
        assert_ne!(network("203.0.113.1"), network("203.0.113.2"));
        assert_eq!(network("::ffff:203.0.113.1"), network("203.0.113.1"));
        assert_eq!(network("2001:db8:1:2::1").to_string(), "2001:db8:1:2::/64");
        assert_eq!(network("203.0.113.1").to_string(), "203.0.113.1");
    }

    #[test]
    fn tells_the_home_from_the_internet() {
        for local in [
            "127.0.0.1",
            "::1",
            "192.168.1.2",
            "10.0.0.1",
            "169.254.1.1",
            "100.64.0.7",
            "fd00::1",
            "fe80::1",
        ] {
            assert!(network(local).is_local(), "{local}");
        }
        for internet in ["203.0.113.1", "100.128.0.1", "2001:db8::1", "::ffff:8.8.8.8"] {
            assert!(!network(internet).is_local(), "{internet}");
        }
    }
}
