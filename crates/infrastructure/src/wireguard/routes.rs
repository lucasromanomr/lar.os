//! Reads `/proc/net/route`: IPv4 routes with the interface each goes through.

use std::net::Ipv4Addr;

use lar_domain::wireguard::{HostRoute, Ipv4Net};

/// Routes of the table. Addresses are hex in the kernel's byte order
/// (little-endian on every machine LarOS runs on).
pub(super) fn parse_routes(table: &str) -> Vec<HostRoute> {
    table
        .lines()
        .skip(1)
        .filter_map(|row| {
            let f: Vec<&str> = row.split_whitespace().collect();
            let (iface, dest, mask) = (f.first()?, f.get(1)?, f.get(7)?);
            let dest = Ipv4Addr::from(u32::from_str_radix(dest, 16).ok()?.swap_bytes());
            let mask = u32::from_str_radix(mask, 16).ok()?.swap_bytes();
            let net = Ipv4Net::new(dest, u8::try_from(mask.count_ones()).ok()?)?;
            Some(HostRoute {
                interface: (*iface).to_owned(),
                net,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_kernel_table() {
        let table = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
eth0\t00000000\t0108A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0\n\
eth0\t0008A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\t0\t0\t0\n\
docker0\t000011AC\t00000000\t0001\t0\t0\t0\t0000FFFF\t0\t0\t0\n";
        let routes = parse_routes(table);
        assert_eq!(routes.len(), 3);
        assert_eq!(routes[0].net.to_string(), "0.0.0.0/0");
        assert_eq!(routes[1].net.to_string(), "192.168.8.0/24");
        assert_eq!(routes[2].interface, "docker0");
        assert_eq!(routes[2].net.to_string(), "172.17.0.0/16");
    }
}
