//! Which link a request reached the server through, so a change that would
//! cut that very link (turning the Wi-Fi radio off) can be refused before the
//! browser that asked for it loses the server.

use std::net::IpAddr;

use super::{InterfaceKind, NetworkInterface, NetworkSnapshot};

/// The two ends of the connection a request came in on. `None` when the
/// server could not tell (a test router, a listener that does not record it).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RequestOrigin {
    /// The server's own address the client connected to.
    pub server: Option<IpAddr>,
    /// The client's address as the server sees it.
    pub client: Option<IpAddr>,
}

impl NetworkSnapshot {
    /// True when the request would lose the server if Wi-Fi went away:
    /// - the client connected to an address of a Wi-Fi interface (the address
    ///   disappears with the radio, whatever other link is up), or
    /// - the client sits on a Wi-Fi subnet that no other connected link
    ///   reaches, so the replies can only go out over Wi-Fi.
    ///
    /// Loopback (a tunnel or proxy on the server itself) and unknown ends
    /// count as not carried by Wi-Fi; the only-uplink rule covers those.
    pub fn wifi_carries(&self, origin: &RequestOrigin) -> bool {
        let is_wifi = |i: &&NetworkInterface| i.kind == InterfaceKind::Wifi;
        if let Some(server) = origin.server.map(|ip| ip.to_canonical())
            && !server.is_loopback()
            && self
                .interfaces
                .iter()
                .filter(is_wifi)
                .any(|i| addresses(i).any(|(ip, _)| ip == server))
        {
            return true;
        }
        let Some(client) = origin.client.map(|ip| ip.to_canonical()) else {
            return false;
        };
        if client.is_loopback() {
            return false;
        }
        let reaches = |i: &NetworkInterface| addresses(i).any(|(ip, prefix)| same_subnet(ip, client, prefix));
        let on_wifi = self.interfaces.iter().filter(is_wifi).any(reaches);
        let elsewhere = self
            .interfaces
            .iter()
            .filter(|i| i.kind != InterfaceKind::Wifi && i.state == super::LinkState::Connected)
            .any(reaches);
        on_wifi && !elsewhere
    }
}

/// The interface's addresses with their prefix lengths; malformed entries are skipped.
fn addresses(i: &NetworkInterface) -> impl Iterator<Item = (IpAddr, u8)> + '_ {
    i.ipv4.iter().chain(&i.ipv6).filter_map(|cidr| {
        let (ip, prefix) = cidr.split_once('/').unwrap_or((cidr, ""));
        let ip: IpAddr = ip.parse().ok()?;
        let max = if ip.is_ipv4() { 32 } else { 128 };
        let prefix = prefix.parse().unwrap_or(max).min(max);
        Some((ip, prefix))
    })
}

/// Whether `a` and `b` share the first `prefix` bits (never across families).
fn same_subnet(a: IpAddr, b: IpAddr, prefix: u8) -> bool {
    let (a, b, bits) = match (a, b) {
        (IpAddr::V4(a), IpAddr::V4(b)) => (u128::from(a.to_bits()), u128::from(b.to_bits()), 32),
        (IpAddr::V6(a), IpAddr::V6(b)) => (a.to_bits(), b.to_bits(), 128),
        _ => return false,
    };
    let prefix = u32::from(prefix);
    if prefix == 0 {
        return true;
    }
    let shift = bits - prefix;
    (a >> shift) == (b >> shift)
}

#[cfg(test)]
mod tests {
    use super::super::{InterfaceName, LinkState};
    use super::*;

    fn iface(name: &str, kind: InterfaceKind, ipv4: &[&str], ipv6: &[&str]) -> NetworkInterface {
        NetworkInterface {
            name: InterfaceName::parse(name).unwrap(),
            kind,
            state: LinkState::Connected,
            mac: None,
            ipv4: ipv4.iter().map(|s| (*s).to_owned()).collect(),
            ipv6: ipv6.iter().map(|s| (*s).to_owned()).collect(),
            gateway: Some("192.168.1.1".to_owned()),
            connection: None,
            is_primary: false,
        }
    }

    fn snapshot(eth: &[&str]) -> NetworkSnapshot {
        NetworkSnapshot {
            interfaces: vec![
                iface("eth0", InterfaceKind::Ethernet, eth, &[]),
                iface(
                    "wlan0",
                    InterfaceKind::Wifi,
                    &["192.168.8.20/24"],
                    &["fd00::20/64"],
                ),
            ],
            wifi_enabled: true,
        }
    }

    fn origin(server: &str, client: &str) -> RequestOrigin {
        RequestOrigin {
            server: server.parse().ok(),
            client: client.parse().ok(),
        }
    }

    #[test]
    fn connected_to_the_wifi_address() {
        let s = snapshot(&["192.168.1.10/24"]);
        assert!(s.wifi_carries(&origin("192.168.8.20", "192.168.1.50")));
        // Dual-stack listeners report IPv4 as mapped IPv6.
        assert!(s.wifi_carries(&origin("::ffff:192.168.8.20", "203.0.113.9")));
        assert!(s.wifi_carries(&origin("fd00::20", "fd00::99")));
        assert!(!s.wifi_carries(&origin("192.168.1.10", "192.168.1.50")));
    }

    #[test]
    fn client_only_on_the_wifi_subnet() {
        let s = snapshot(&["192.168.1.10/24"]);
        assert!(s.wifi_carries(&origin("192.168.1.10", "192.168.8.77")));
        // The same subnet on the cable too: replies can leave through it.
        let shared = snapshot(&["192.168.8.10/24"]);
        assert!(!shared.wifi_carries(&origin("192.168.8.10", "192.168.8.77")));
        // Routed clients follow the default route, which can move to the cable.
        assert!(!s.wifi_carries(&origin("192.168.1.10", "203.0.113.9")));
    }

    #[test]
    fn loopback_and_unknown_are_not_carried() {
        let s = snapshot(&["192.168.1.10/24"]);
        assert!(!s.wifi_carries(&origin("127.0.0.1", "127.0.0.1")));
        assert!(!s.wifi_carries(&RequestOrigin::default()));
        assert!(!s.wifi_carries(&origin("", "192.168.1.50")));
    }

    #[test]
    fn subnet_math() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        assert!(same_subnet(ip("10.0.0.1"), ip("10.0.255.9"), 16));
        assert!(!same_subnet(ip("10.0.0.1"), ip("10.1.0.1"), 16));
        assert!(same_subnet(ip("10.0.0.1"), ip("9.9.9.9"), 0));
        assert!(same_subnet(ip("10.0.0.1"), ip("10.0.0.1"), 32));
        assert!(!same_subnet(ip("10.0.0.1"), ip("::1"), 0));
        assert!(same_subnet(ip("fe80::1"), ip("fe80::abcd"), 64));
    }
}
