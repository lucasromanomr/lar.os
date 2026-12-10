//! Pure translations between NetworkManager's numbers and the domain. No D-Bus
//! here, so all of it is unit-tested.

use lar_domain::network::{InterfaceKind, LinkState, PrimaryLink, WifiSecurity};

// NMDeviceType
const TYPE_ETHERNET: u32 = 1;
const TYPE_WIFI: u32 = 2;
const TYPE_LOOPBACK: u32 = 32;

// NM80211ApFlags / NM80211ApSecurityFlags
const AP_PRIVACY: u32 = 0x1;
const KEY_MGMT_PSK: u32 = 0x100;
const KEY_MGMT_802_1X: u32 = 0x200;
const KEY_MGMT_SAE: u32 = 0x400;
const KEY_MGMT_EAP_SUITE_B_192: u32 = 0x2000;

/// NMActiveConnectionState values the adapter waits for.
pub const ACTIVE_ACTIVATED: u32 = 2;
pub const ACTIVE_DEACTIVATED: u32 = 4;
/// NMDeviceState: fully connected.
pub const DEVICE_ACTIVATED: u32 = 100;

/// Metric given to the chosen primary link, unless a profile already goes lower.
pub const PRIMARY_METRIC: i64 = 50;

pub fn interface_kind(device_type: u32) -> InterfaceKind {
    match device_type {
        TYPE_ETHERNET => InterfaceKind::Ethernet,
        TYPE_WIFI => InterfaceKind::Wifi,
        _ => InterfaceKind::Other,
    }
}

pub fn link_state(device_state: u32) -> LinkState {
    match device_state {
        10 => LinkState::Unmanaged,
        30 | 110 | 120 => LinkState::Disconnected,
        40..=90 => LinkState::Connecting,
        DEVICE_ACTIVATED => LinkState::Connected,
        _ => LinkState::Unavailable,
    }
}

/// Hides loopback and the unmanaged virtual devices Docker creates (veth, bridges).
pub fn is_listed(device_type: u32, device_state: u32) -> bool {
    device_type != TYPE_LOOPBACK
        && !(interface_kind(device_type) == InterfaceKind::Other
            && link_state(device_state) == LinkState::Unmanaged)
}

pub fn security(flags: u32, wpa_flags: u32, rsn_flags: u32) -> WifiSecurity {
    let key_mgmt = wpa_flags | rsn_flags;
    if key_mgmt & (KEY_MGMT_802_1X | KEY_MGMT_EAP_SUITE_B_192) != 0 {
        WifiSecurity::Enterprise
    } else if key_mgmt & KEY_MGMT_PSK != 0 {
        // WPA2/WPA3 transition networks accept a plain PSK too.
        WifiSecurity::WpaPersonal
    } else if key_mgmt & KEY_MGMT_SAE != 0 {
        WifiSecurity::Wpa3Personal
    } else if key_mgmt == 0 && flags & AP_PRIVACY != 0 {
        WifiSecurity::Wep
    } else {
        // Open, or OWE ("enhanced open"), which needs no password either.
        WifiSecurity::Open
    }
}

/// `802-11-wireless-security.key-mgmt` for a new profile with a password.
pub fn key_mgmt(security: Option<WifiSecurity>) -> &'static str {
    match security {
        Some(WifiSecurity::Wpa3Personal) => "sae",
        _ => "wpa-psk",
    }
}

/// The link carrying the default route with the lowest metric (first wins a tie).
pub fn primary_interface<'a>(default_routes: &[(&'a str, Option<u32>)]) -> Option<&'a str> {
    default_routes
        .iter()
        .filter_map(|(name, metric)| metric.map(|m| (*name, m)))
        .min_by_key(|(_, m)| *m)
        .map(|(name, _)| name)
}

/// An active link as seen when planning metrics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkMetrics {
    pub name: String,
    pub kind: InterfaceKind,
    /// `ipv4.route-metric` in the saved profile; -1 means "device default".
    pub profile: i64,
    /// The same field in the running (applied) connection.
    pub applied: i64,
}

/// What -1 turns into for a device kind (NetworkManager's defaults).
fn effective(kind: InterfaceKind, metric: i64) -> i64 {
    if metric >= 0 {
        return metric;
    }
    match kind {
        InterfaceKind::Ethernet => 100,
        InterfaceKind::Wifi => 600,
        InterfaceKind::Other => 100,
    }
}

/// The links whose running metric must change, with the metric to apply.
/// The primary gets one below every other link; the rest go back to their profile.
pub fn metric_plan(links: &[LinkMetrics], primary: &PrimaryLink) -> Vec<(String, i64)> {
    let primary_name = match primary {
        PrimaryLink::Automatic => None,
        PrimaryLink::Interface(name) => Some(name.as_str()),
    };
    let lowest_other = links
        .iter()
        .filter(|l| Some(l.name.as_str()) != primary_name)
        .map(|l| effective(l.kind, l.profile))
        .min();
    let primary_metric = lowest_other.map_or(PRIMARY_METRIC, |low| PRIMARY_METRIC.min(low - 1).max(0));
    links
        .iter()
        .filter_map(|l| {
            let wanted = if Some(l.name.as_str()) == primary_name {
                primary_metric
            } else {
                l.profile
            };
            (wanted != l.applied).then(|| (l.name.clone(), wanted))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use lar_domain::network::InterfaceName;

    use super::*;

    #[test]
    fn device_kinds_and_states() {
        assert_eq!(interface_kind(1), InterfaceKind::Ethernet);
        assert_eq!(interface_kind(2), InterfaceKind::Wifi);
        assert_eq!(interface_kind(13), InterfaceKind::Other);
        assert_eq!(link_state(100), LinkState::Connected);
        assert_eq!(link_state(70), LinkState::Connecting);
        assert_eq!(link_state(30), LinkState::Disconnected);
        assert_eq!(link_state(120), LinkState::Disconnected);
        assert_eq!(link_state(10), LinkState::Unmanaged);
        assert_eq!(link_state(20), LinkState::Unavailable);
        assert_eq!(link_state(0), LinkState::Unavailable);
    }

    #[test]
    fn hides_loopback_and_unmanaged_virtual_devices() {
        assert!(!is_listed(32, 100));
        assert!(!is_listed(13, 10)); // docker0 bridge, unmanaged
        assert!(is_listed(13, 100)); // a bridge NetworkManager manages
        assert!(is_listed(1, 10)); // an unmanaged cable is still worth showing
    }

    #[test]
    fn access_point_security() {
        assert_eq!(security(0, 0, 0), WifiSecurity::Open);
        assert_eq!(security(1, 0, 0), WifiSecurity::Wep);
        assert_eq!(security(1, 0, 0x188), WifiSecurity::WpaPersonal);
        assert_eq!(security(1, 0x10a, 0), WifiSecurity::WpaPersonal);
        assert_eq!(security(1, 0, 0x588), WifiSecurity::WpaPersonal); // WPA2/WPA3 transition
        assert_eq!(security(1, 0, 0x488), WifiSecurity::Wpa3Personal);
        assert_eq!(security(1, 0, 0x288), WifiSecurity::Enterprise);
        assert_eq!(security(1, 0, 0x2000), WifiSecurity::Enterprise);
        assert_eq!(security(0, 0, 0x800), WifiSecurity::Open); // OWE
        assert_eq!(key_mgmt(Some(WifiSecurity::Wpa3Personal)), "sae");
        assert_eq!(key_mgmt(None), "wpa-psk");
    }

    #[test]
    fn picks_lowest_default_route() {
        assert_eq!(
            primary_interface(&[("eth0", Some(100)), ("wlan0", Some(600))]),
            Some("eth0")
        );
        assert_eq!(
            primary_interface(&[("eth0", Some(100)), ("wlan0", Some(50))]),
            Some("wlan0")
        );
        assert_eq!(
            primary_interface(&[("eth0", None), ("wlan0", Some(600))]),
            Some("wlan0")
        );
        assert_eq!(primary_interface(&[("eth0", None)]), None);
    }

    fn pi(eth_applied: i64, wlan_applied: i64) -> Vec<LinkMetrics> {
        // Netplan writes explicit metrics: eth0 100, wlan0 600.
        vec![
            LinkMetrics {
                name: "eth0".into(),
                kind: InterfaceKind::Ethernet,
                profile: 100,
                applied: eth_applied,
            },
            LinkMetrics {
                name: "wlan0".into(),
                kind: InterfaceKind::Wifi,
                profile: 600,
                applied: wlan_applied,
            },
        ]
    }

    fn link(name: &str) -> PrimaryLink {
        PrimaryLink::Interface(InterfaceName::parse(name).unwrap())
    }

    #[test]
    fn plan_for_wifi_primary_on_the_pi() {
        assert_eq!(
            metric_plan(&pi(100, 600), &link("wlan0")),
            [("wlan0".to_owned(), 50)]
        );
        // Already applied: nothing to do, so re-applying is harmless.
        assert!(metric_plan(&pi(100, 50), &link("wlan0")).is_empty());
        // Switching back to the cable restores Wi-Fi's own metric.
        assert_eq!(
            metric_plan(&pi(100, 50), &link("eth0")),
            [("eth0".to_owned(), 50), ("wlan0".to_owned(), 600)]
        );
        assert_eq!(
            metric_plan(&pi(50, 600), &PrimaryLink::Automatic),
            [("eth0".to_owned(), 100)]
        );
    }

    #[test]
    fn primary_goes_below_low_profiles() {
        let mut links = pi(100, 600);
        links[0].profile = 20;
        links[0].applied = 20;
        assert_eq!(metric_plan(&links, &link("wlan0")), [("wlan0".to_owned(), 19)]);
        links[0].profile = 0;
        links[0].applied = 0;
        assert_eq!(metric_plan(&links, &link("wlan0")), [("wlan0".to_owned(), 0)]);
    }

    #[test]
    fn default_profile_metrics() {
        let links = vec![
            LinkMetrics {
                name: "eth0".into(),
                kind: InterfaceKind::Ethernet,
                profile: -1,
                applied: -1,
            },
            LinkMetrics {
                name: "wlan0".into(),
                kind: InterfaceKind::Wifi,
                profile: -1,
                applied: -1,
            },
        ];
        assert_eq!(metric_plan(&links, &link("wlan0")), [("wlan0".to_owned(), 50)]);
        assert!(metric_plan(&links, &PrimaryLink::Automatic).is_empty());
        // The primary link is not among the active links: others keep their profile.
        assert!(metric_plan(&links, &link("usb0")).is_empty());
    }
}
