use std::fmt;

use crate::DomainError;

/// A kernel interface name such as `eth0` or `wlan0`: 1 to 15 bytes of
/// letters, digits, `_`, `.` and `-`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InterfaceName(String);

impl InterfaceName {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let ok = (1..=15).contains(&raw.len())
            && raw
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'));
        if !ok || raw == "." || raw == ".." {
            return Err(DomainError::Invalid(format!("{raw:?} is not an interface name")));
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for InterfaceName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterfaceKind {
    Ethernet,
    Wifi,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkState {
    Connected,
    Connecting,
    Disconnected,
    Unavailable,
    Unmanaged,
}

/// One network device as the network manager sees it right now.
#[derive(Debug, Clone, PartialEq)]
pub struct NetworkInterface {
    pub name: InterfaceName,
    pub kind: InterfaceKind,
    pub state: LinkState,
    pub mac: Option<String>,
    /// Addresses with prefix, e.g. `192.168.8.181/24`.
    pub ipv4: Vec<String>,
    pub ipv6: Vec<String>,
    pub gateway: Option<String>,
    /// Name of the active connection profile (for Wi-Fi usually the SSID).
    pub connection: Option<String>,
    /// Carries the default route with the lowest metric: where traffic leaves.
    pub is_primary: bool,
}

impl NetworkInterface {
    /// Connected with a gateway: the server can reach the outside through it.
    pub fn has_default_route(&self) -> bool {
        self.state == LinkState::Connected && self.gateway.is_some()
    }
}

/// Everything the network manager reports in one read.
#[derive(Debug, Clone, PartialEq)]
pub struct NetworkSnapshot {
    pub interfaces: Vec<NetworkInterface>,
    pub wifi_enabled: bool,
}

impl NetworkSnapshot {
    pub fn find(&self, name: &InterfaceName) -> Option<&NetworkInterface> {
        self.interfaces.iter().find(|i| &i.name == name)
    }

    pub fn wifi(&self) -> impl Iterator<Item = &NetworkInterface> {
        self.interfaces.iter().filter(|i| i.kind == InterfaceKind::Wifi)
    }

    /// True when `pred` matches every link that has a default route (and there is at
    /// least one): taking those links down would cut the server off.
    pub fn only_routes_through(&self, pred: impl Fn(&NetworkInterface) -> bool) -> bool {
        let mut routed = self
            .interfaces
            .iter()
            .filter(|i| i.has_default_route())
            .peekable();
        routed.peek().is_some() && routed.all(pred)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn iface(name: &str, kind: InterfaceKind, gateway: bool) -> NetworkInterface {
        NetworkInterface {
            name: InterfaceName::parse(name).unwrap(),
            kind,
            state: LinkState::Connected,
            mac: None,
            ipv4: vec![],
            ipv6: vec![],
            gateway: gateway.then(|| "192.168.8.1".to_owned()),
            connection: None,
            is_primary: false,
        }
    }

    #[test]
    fn interface_names() {
        assert!(InterfaceName::parse("eth0").is_ok());
        assert!(InterfaceName::parse("wlp1s0.100").is_ok());
        for bad in ["", "..", "a/b", "eth 0", "0123456789abcdef", "wlan0\n"] {
            assert!(InterfaceName::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn only_route_detection() {
        let both = NetworkSnapshot {
            interfaces: vec![
                iface("eth0", InterfaceKind::Ethernet, true),
                iface("wlan0", InterfaceKind::Wifi, true),
            ],
            wifi_enabled: true,
        };
        let is_wifi = |i: &NetworkInterface| i.kind == InterfaceKind::Wifi;
        assert!(!both.only_routes_through(is_wifi));

        let wifi_only = NetworkSnapshot {
            interfaces: vec![
                iface("eth0", InterfaceKind::Ethernet, false),
                iface("wlan0", InterfaceKind::Wifi, true),
            ],
            wifi_enabled: true,
        };
        assert!(wifi_only.only_routes_through(is_wifi));

        let none = NetworkSnapshot {
            interfaces: vec![iface("wlan0", InterfaceKind::Wifi, false)],
            wifi_enabled: true,
        };
        assert!(!none.only_routes_through(is_wifi));
    }
}
