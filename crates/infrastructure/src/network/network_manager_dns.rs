use std::collections::HashMap;
use std::net::IpAddr;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::network::{DnsSettings, DnsState};
use zbus::Variant;

use super::nm_bus::{NM, NM_PATH, NmBus, Props, prop};

const DNS_MANAGER_PATH: &str = "/org/freedesktop/NetworkManager/DnsManager";
const IFACE_DNS_MANAGER: &str = "org.freedesktop.NetworkManager.DnsManager";
const GLOBAL_DNS: &str = "GlobalDnsConfiguration";

/// The machine-wide DNS servers through NetworkManager's global DNS
/// configuration. It overrides every connection's own servers, profiles are
/// left alone (netplan's live in `/run` and would be lost), and NetworkManager
/// keeps it across restarts in its own state file.
#[derive(Debug, Clone)]
pub struct NetworkManagerDns {
    bus: NmBus,
}

impl NetworkManagerDns {
    pub fn new(bus: NmBus) -> Self {
        Self { bus }
    }
}

#[async_trait]
impl DnsSettings for NetworkManagerDns {
    async fn read(&self) -> Result<DnsState, DomainError> {
        let global: Props = self.bus.get(NM_PATH, NM, GLOBAL_DNS).await?;
        let live: Vec<Props> = self
            .bus
            .get(DNS_MANAGER_PATH, IFACE_DNS_MANAGER, "Configuration")
            .await?;
        Ok(DnsState {
            configured: global_servers(&global),
            in_use: servers_in_use(&live),
        })
    }

    async fn write(&self, servers: &[IpAddr]) -> Result<(), DomainError> {
        let servers: Vec<String> = servers.iter().map(ToString::to_string).collect();
        self.bus
            .set(NM_PATH, NM, GLOBAL_DNS, global_config(servers))
            .await
    }
}

/// `{ "domains": { "*": { "servers": [...] } } }`, or `{}` to drop the global
/// configuration and go back to each connection's servers.
fn global_config(servers: Vec<String>) -> Variant<'static> {
    if servers.is_empty() {
        return Variant::from(HashMap::<&str, Variant<'static>>::new());
    }
    let any_domain = HashMap::from([("servers", Variant::from(servers))]);
    let domains = HashMap::from([("*", Variant::from(any_domain))]);
    Variant::from(HashMap::from([
        ("domains", Variant::from(domains)),
        ("searches", Variant::from(Vec::<String>::new())),
        ("options", Variant::from(Vec::<String>::new())),
    ]))
}

/// The servers of the `*` domain; anything unreadable counts as none.
fn global_servers(global: &Props) -> Vec<IpAddr> {
    let servers = prop::<Props>(global, "domains")
        .and_then(|domains| prop::<Props>(&domains, "*"))
        .and_then(|any| prop::<Vec<String>>(&any, "servers"))
        .unwrap_or_default();
    parse_all(servers)
}

/// Every `nameservers` entry of NetworkManager's live DNS configuration, without repeats.
fn servers_in_use(live: &[Props]) -> Vec<IpAddr> {
    let mut all: Vec<IpAddr> = Vec::new();
    for entry in live {
        for ip in parse_all(prop::<Vec<String>>(entry, "nameservers").unwrap_or_default()) {
            if !all.contains(&ip) {
                all.push(ip);
            }
        }
    }
    all
}

/// IPv6 servers may carry a zone (`fe80::1%eth0`); the zone is dropped.
fn parse_all(servers: Vec<String>) -> Vec<IpAddr> {
    servers
        .iter()
        .filter_map(|s| s.split('%').next()?.parse().ok())
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use zbus::OwnedVariant;

    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    /// Sends `value` as a property would travel and decodes it as `Get` returns it.
    fn as_props(value: Variant<'_>) -> Props {
        let msg = zbus::Message::method_call("/test", "Reply")
            .build(&(value,))
            .unwrap();
        let back: OwnedVariant = msg.body().deserialize().unwrap();
        Variant::from(back).downcast().unwrap()
    }

    #[test]
    fn the_written_config_reads_back() {
        let written = as_props(global_config(vec![
            "1.1.1.1".into(),
            "2606:4700:4700::1111".into(),
        ]));
        assert_eq!(
            global_servers(&written),
            [ip("1.1.1.1"), ip("2606:4700:4700::1111")]
        );
        let cleared = as_props(global_config(Vec::new()));
        assert!(cleared.is_empty());
        assert!(global_servers(&cleared).is_empty());
    }

    #[test]
    fn servers_in_use_join_every_connection() {
        let entry = |servers: &[&str]| {
            as_props(Variant::from(HashMap::from([(
                "nameservers",
                Variant::from(servers.iter().map(|s| s.to_string()).collect::<Vec<_>>()),
            )])))
        };
        let live = [entry(&["192.168.8.1", "fe80::1%eth0"]), entry(&["192.168.8.1"])];
        assert_eq!(servers_in_use(&live), [ip("192.168.8.1"), ip("fe80::1")]);
    }
}
