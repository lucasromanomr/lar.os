//! Living next to other VPNs: what else runs WireGuard here, which port and
//! network are free, and the checks that refuse a clash.

use std::collections::BTreeSet;

use super::{INTERFACE, Ipv4Net};
use crate::DomainError;

/// The usual WireGuard port; suggestions start here.
const FIRST_PORT: u16 = 51820;

/// Another WireGuard server on this machine, which LarOS leaves alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForeignTunnel {
    /// Container or interface name (`lar-wireguard`, `wg0`).
    pub name: String,
    /// The container's image; `None` for a host interface.
    pub image: Option<String>,
    /// UDP ports it listens on.
    pub ports: Vec<u16>,
    pub running: bool,
}

/// A network the machine routes, and through which interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostRoute {
    pub interface: String,
    pub net: Ipv4Net,
}

impl HostRoute {
    /// A route of the home network: not Docker, Tailscale, WireGuard or loopback.
    pub fn is_lan(&self) -> bool {
        let skip = [
            "lo",
            "docker",
            "br-",
            "veth",
            "tailscale",
            "wg",
            "larwg",
            "virbr",
            "cni",
            "flannel",
        ];
        !skip.iter().any(|p| self.interface.starts_with(p)) && self.net.prefix() > 0
    }
}

/// Refuses `port` when something other than LarOS's own running interface
/// (`own`) uses it, suggesting a free one.
pub fn check_port(port: u16, taken: &BTreeSet<u16>, own: Option<u16>) -> Result<(), DomainError> {
    if own == Some(port) || !taken.contains(&port) {
        return Ok(());
    }
    let suggestion = suggest_port(taken, own);
    Err(DomainError::conflict(
        "wireguard_port_in_use",
        format!("port {port} is already in use, try {suggestion}"),
    )
    .with("port", port)
    .with("suggestion", suggestion))
}

/// The first free port from 51820 up (LarOS's own counts as free).
pub fn suggest_port(taken: &BTreeSet<u16>, own: Option<u16>) -> u16 {
    (FIRST_PORT..u16::MAX)
        .find(|p| own == Some(*p) || !taken.contains(p))
        .unwrap_or(FIRST_PORT)
}

/// Refuses `subnet` when it overlaps a network routed through another interface.
pub fn check_subnet(subnet: &Ipv4Net, routes: &[HostRoute]) -> Result<(), DomainError> {
    match routes
        .iter()
        .find(|r| r.interface != INTERFACE && r.net.prefix() > 0 && r.net.overlaps(subnet))
    {
        None => Ok(()),
        Some(r) => Err(DomainError::conflict(
            "wireguard_subnet_overlap",
            format!("{subnet} overlaps {} on {}", r.net, r.interface),
        )
        .with("subnet", r.net)
        .with("interface", &r.interface)),
    }
}

/// A free `/24` for the tunnel: `10.14.0.0/24` or the next that clashes with nothing.
pub fn suggest_subnet(routes: &[HostRoute]) -> Ipv4Net {
    let avoid = Ipv4Net::slash24(10, 8, 0);
    (14u8..=254)
        .map(|b| Ipv4Net::slash24(10, b, 0))
        // wg-easy's default network: never suggested even when its container hides it.
        .find(|n| *n != avoid && check_subnet(n, routes).is_ok())
        .unwrap_or(Ipv4Net::slash24(10, 14, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(interface: &str, net: &str) -> HostRoute {
        HostRoute {
            interface: interface.into(),
            net: Ipv4Net::parse(net).unwrap(),
        }
    }

    #[test]
    fn ports_skip_what_is_taken_but_not_our_own() {
        let taken = BTreeSet::from([51820, 51821]);
        assert_eq!(suggest_port(&taken, None), 51822);
        assert_eq!(suggest_port(&taken, Some(51820)), 51820);
        assert!(check_port(51822, &taken, None).is_ok());
        assert!(check_port(51820, &taken, Some(51820)).is_ok());
        let e = check_port(51820, &taken, None).unwrap_err();
        assert_eq!(e.code(), Some("wireguard_port_in_use"));
    }

    #[test]
    fn subnets_avoid_routed_networks() {
        let routes = [route("eth0", "10.14.0.0/16"), route("larwg0", "10.15.0.0/24")];
        assert_eq!(suggest_subnet(&routes).to_string(), "10.15.0.0/24");
        assert!(check_subnet(&Ipv4Net::parse("10.15.0.0/24").unwrap(), &routes).is_ok());
        let e = check_subnet(&Ipv4Net::parse("10.14.3.0/24").unwrap(), &routes).unwrap_err();
        assert_eq!(e.code(), Some("wireguard_subnet_overlap"));
        // The default route never counts as an overlap.
        assert!(
            check_subnet(
                &Ipv4Net::parse("10.20.0.0/24").unwrap(),
                &[route("eth0", "0.0.0.0/0")]
            )
            .is_ok()
        );
    }

    #[test]
    fn lan_routes_skip_virtual_interfaces() {
        assert!(route("eth0", "192.168.8.0/24").is_lan());
        assert!(route("wlan0", "192.168.8.0/24").is_lan());
        assert!(!route("docker0", "172.17.0.0/16").is_lan());
        assert!(!route("br-1a2b", "172.18.0.0/16").is_lan());
        assert!(!route("tailscale0", "100.64.0.0/10").is_lan());
        assert!(!route("eth0", "0.0.0.0/0").is_lan());
    }
}
