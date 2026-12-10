//! Which home networks to offer on the tailnet ("advertise routes").

use std::net::Ipv4Addr;

/// Interfaces that are never the home network: containers, bridges, VPNs.
const SKIPPED_PREFIXES: [&str; 7] = ["lo", "docker", "br-", "veth", "tailscale", "wg", "virbr"];

/// The private IPv4 networks of the physical interfaces, as `a.b.c.d/len`,
/// sorted and without duplicates. Input: (interface, address, netmask).
pub(super) fn lan_routes(interfaces: &[(String, Ipv4Addr, Ipv4Addr)]) -> Vec<String> {
    let mut routes: Vec<String> = interfaces
        .iter()
        .filter(|(name, ip, _)| ip.is_private() && !SKIPPED_PREFIXES.iter().any(|p| name.starts_with(p)))
        .map(|(_, ip, mask)| {
            let len = u32::from(*mask).leading_ones();
            let network = Ipv4Addr::from(u32::from(*ip) & u32::from(*mask));
            format!("{network}/{len}")
        })
        .collect();
    routes.sort();
    routes.dedup();
    routes
}

/// The machine's interfaces in the shape [`lan_routes`] takes.
pub(super) fn system_interfaces() -> Vec<(String, Ipv4Addr, Ipv4Addr)> {
    if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.addr {
            if_addrs::IfAddr::V4(v4) => Some((i.name, v4.ip, v4.netmask)),
            if_addrs::IfAddr::V6(_) => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn iface(name: &str, ip: &str, mask: &str) -> (String, Ipv4Addr, Ipv4Addr) {
        (name.into(), ip.parse().unwrap(), mask.parse().unwrap())
    }

    #[test]
    fn home_networks_only() {
        let routes = lan_routes(&[
            iface("eth0", "192.168.8.181", "255.255.255.0"),
            iface("wlan0", "192.168.8.182", "255.255.255.0"),
            iface("docker0", "172.17.0.1", "255.255.0.0"),
            iface("br-1a2b", "172.18.0.1", "255.255.0.0"),
            iface("tailscale0", "100.101.102.103", "255.255.255.255"),
            iface("eth1", "10.1.2.3", "255.0.0.0"),
            iface("lo", "127.0.0.1", "255.0.0.0"),
            iface("ppp0", "203.0.113.5", "255.255.255.255"),
        ]);
        assert_eq!(routes, ["10.0.0.0/8", "192.168.8.0/24"]);
    }
}
