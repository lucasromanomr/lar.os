//! The server's settings, as the owner chooses them.

use std::net::IpAddr;

use super::{Endpoint, Ipv4Net, KeyPair};
use crate::DomainError;

/// DNS servers handed to devices (at most three, may be empty).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DnsServers(Vec<IpAddr>);

impl DnsServers {
    pub fn new(servers: Vec<IpAddr>) -> Result<Self, DomainError> {
        if servers.len() > 3 {
            return Err(DomainError::invalid(
                "wireguard_bad_dns",
                "at most three DNS servers",
            ));
        }
        Ok(Self(servers))
    }

    /// Reads a list as the database keeps it: addresses separated by commas.
    pub fn parse(text: &str) -> Result<Self, DomainError> {
        let list = text
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                s.parse().map_err(|_| {
                    DomainError::invalid("wireguard_bad_dns", format!("{s} is not an IP address"))
                        .with("value", s)
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        Self::new(list)
    }

    pub fn as_slice(&self) -> &[IpAddr] {
        &self.0
    }

    /// `1.1.1.1, 9.9.9.9`, or empty.
    pub fn joined(&self) -> String {
        self.0
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// What the owner sets in the form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerSettings {
    pub endpoint: Endpoint,
    /// UDP port the server listens on.
    pub port: u16,
    /// Network of the tunnel; the server takes its first address.
    pub subnet: Ipv4Net,
    /// Devices send all their traffic through the server, not only the home network's.
    pub route_all: bool,
    pub dns: DnsServers,
}

impl ServerSettings {
    /// Checks the rules that need no knowledge of the machine.
    pub fn new(
        endpoint: Endpoint,
        port: u16,
        subnet: Ipv4Net,
        route_all: bool,
        dns: DnsServers,
    ) -> Result<Self, DomainError> {
        if port < 1024 {
            return Err(DomainError::invalid(
                "wireguard_bad_port",
                "use a port from 1024 to 65535",
            ));
        }
        let private = ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"]
            .iter()
            .filter_map(|n| Ipv4Net::parse(n))
            .any(|n| n.prefix() <= subnet.prefix() && n.contains(subnet.addr()));
        if !private || !(16..=28).contains(&subnet.prefix()) {
            return Err(DomainError::invalid(
                "wireguard_bad_subnet",
                "the VPN network must be a private network from /16 to /28",
            )
            .with("subnet", subnet));
        }
        Ok(Self {
            endpoint,
            port,
            subnet,
            route_all,
            dns,
        })
    }

    /// The server's own address inside the tunnel.
    pub fn server_address(&self) -> std::net::Ipv4Addr {
        self.subnet.host(1)
    }

    /// Addresses devices can take: from `.2` to the one before broadcast.
    pub fn client_addresses(&self) -> impl Iterator<Item = std::net::Ipv4Addr> + '_ {
        let size = 1u32 << (32 - u32::from(self.subnet.prefix()));
        (2..size - 1).map(|n| self.subnet.host(n))
    }
}

/// The server as kept in the database: settings, its key pair and the switch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredServer {
    pub settings: ServerSettings,
    pub keys: KeyPair,
    pub enabled: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(subnet: &str, port: u16) -> Result<ServerSettings, DomainError> {
        ServerSettings::new(
            Endpoint::parse("casa.example.com").unwrap(),
            port,
            Ipv4Net::parse(subnet).unwrap(),
            false,
            DnsServers::default(),
        )
    }

    #[test]
    fn needs_a_private_network_and_a_high_port() {
        assert!(settings("10.14.0.0/24", 51820).is_ok());
        assert!(settings("192.168.77.0/24", 51820).is_ok());
        assert!(settings("8.8.8.0/24", 51820).is_err());
        assert!(settings("10.0.0.0/8", 51820).is_err());
        assert!(settings("10.14.0.0/30", 51820).is_err());
        assert!(settings("10.14.0.0/24", 53).is_err());
    }

    #[test]
    fn hands_out_addresses_after_the_server() {
        let s = settings("10.14.0.0/28", 51820).unwrap();
        assert_eq!(s.server_address().to_string(), "10.14.0.1");
        let all: Vec<_> = s.client_addresses().collect();
        assert_eq!(all.first().unwrap().to_string(), "10.14.0.2");
        assert_eq!(all.last().unwrap().to_string(), "10.14.0.14");
    }

    #[test]
    fn reads_dns_lists() {
        assert_eq!(
            DnsServers::parse("1.1.1.1, 9.9.9.9").unwrap().joined(),
            "1.1.1.1, 9.9.9.9"
        );
        assert!(DnsServers::parse("").unwrap().as_slice().is_empty());
        assert!(DnsServers::parse("one").is_err());
        assert!(DnsServers::parse("1.1.1.1,1.1.1.2,1.1.1.3,1.1.1.4").is_err());
    }
}
