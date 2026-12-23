use std::net::IpAddr;

use lar_domain::DomainError;
use lar_domain::certificates::NetworkIdentity;

/// Host name from the kernel and addresses from the network interfaces.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemNetworkIdentity;

impl NetworkIdentity for SystemNetworkIdentity {
    fn hostname(&self) -> Result<String, DomainError> {
        // Small procfs read; fine to do inline.
        std::fs::read_to_string("/proc/sys/kernel/hostname")
            .map(|s| s.trim().to_owned())
            .map_err(|e| DomainError::Read {
                what: "host name",
                reason: e.to_string(),
            })
    }

    fn addresses(&self) -> Result<Vec<IpAddr>, DomainError> {
        let interfaces =
            if_addrs::get_if_addrs().map_err(|e| DomainError::external("network interfaces", e))?;
        let mut ips: Vec<IpAddr> = interfaces.into_iter().map(|i| i.ip()).collect();
        ips.sort();
        ips.dedup();
        Ok(ips)
    }

    fn private_addresses(&self) -> Result<Vec<IpAddr>, DomainError> {
        Ok(self.addresses()?.into_iter().filter(is_private).collect())
    }
}

/// Private, Tailscale CGNAT (100.64/10) or IPv6 unique-local; never loopback or public.
fn is_private(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            v4.is_private() || (a == 100 && (64..128).contains(&b))
        }
        IpAddr::V6(v6) => (v6.segments()[0] & 0xfe00) == 0xfc00,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn keeps_only_private_ranges() {
        for ip in [
            "192.168.0.2",
            "10.1.1.1",
            "172.20.0.1",
            "100.100.1.2",
            "fd7a:115c::1",
        ] {
            assert!(is_private(&ip.parse().unwrap()), "{ip}");
        }
        for ip in ["127.0.0.1", "8.8.8.8", "100.128.0.1", "::1", "2001:db8::1"] {
            assert!(!is_private(&ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn reads_this_machine() {
        assert!(!SystemNetworkIdentity.hostname().unwrap().is_empty());
        assert!(SystemNetworkIdentity.private_addresses().is_ok());
    }
}
