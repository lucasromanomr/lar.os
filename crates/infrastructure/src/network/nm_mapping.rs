//! Pure translations between NetworkManager's numbers and the domain. No D-Bus
//! here, so all of it is unit-tested.

use lar_domain::DomainError;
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

/// The `route-metric` of each IP family, IPv4 first; -1 means "device default".
pub type FamilyMetrics = [i64; 2];

/// The setting groups `FamilyMetrics` maps to, in the same order.
pub const FAMILIES: [&str; 2] = ["ipv4", "ipv6"];

/// An active link as seen when planning metrics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkMetrics {
    pub name: String,
    pub kind: InterfaceKind,
    /// The metrics in the saved profile.
    pub profile: FamilyMetrics,
    /// The same fields in the running (applied) connection.
    pub applied: FamilyMetrics,
}

/// What -1 turns into for a device kind (NetworkManager's defaults, the same
/// for both families).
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

/// The metric the primary gets in one family: one below every other link.
/// `None` when another link already sits at 0, so nothing can beat it.
fn primary_metric(others: &[&LinkMetrics], family: usize) -> Option<i64> {
    match others.iter().map(|l| effective(l.kind, l.profile[family])).min() {
        None => Some(PRIMARY_METRIC),
        Some(0) => None,
        Some(low) => Some(PRIMARY_METRIC.min(low - 1)),
    }
}

/// The links whose running metrics must change, with the metrics to apply.
/// The primary gets one below every other link in each family; the rest go
/// back to their profile. `Conflict` when another link has metric 0, since a
/// tie would not make the chosen link win.
pub fn metric_plan(
    links: &[LinkMetrics],
    primary: &PrimaryLink,
) -> Result<Vec<(String, FamilyMetrics)>, DomainError> {
    let primary_name = match primary {
        PrimaryLink::Automatic => None,
        PrimaryLink::Interface(name) => Some(name.as_str()),
    };
    let is_primary = |l: &LinkMetrics| Some(l.name.as_str()) == primary_name;
    let others: Vec<_> = links.iter().filter(|l| !is_primary(l)).collect();
    let mut chosen = [PRIMARY_METRIC; 2];
    if links.iter().any(is_primary) {
        for (family, metric) in chosen.iter_mut().enumerate() {
            *metric = primary_metric(&others, family).ok_or_else(|| {
                DomainError::Conflict(
                    "another connection already has route metric 0; it cannot be outranked".into(),
                )
            })?;
        }
    }
    Ok(links
        .iter()
        .filter_map(|l| {
            let wanted = if is_primary(l) { chosen } else { l.profile };
            (wanted != l.applied).then(|| (l.name.clone(), wanted))
        })
        .collect())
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
        // Netplan writes explicit metrics: eth0 100, wlan0 600, the same for IPv6.
        vec![
            LinkMetrics {
                name: "eth0".into(),
                kind: InterfaceKind::Ethernet,
                profile: [100, 100],
                applied: [eth_applied; 2],
            },
            LinkMetrics {
                name: "wlan0".into(),
                kind: InterfaceKind::Wifi,
                profile: [600, 600],
                applied: [wlan_applied; 2],
            },
        ]
    }

    fn link(name: &str) -> PrimaryLink {
        PrimaryLink::Interface(InterfaceName::parse(name).unwrap())
    }

    fn plan(links: &[LinkMetrics], primary: &PrimaryLink) -> Vec<(String, FamilyMetrics)> {
        metric_plan(links, primary).unwrap()
    }

    #[test]
    fn plan_for_wifi_primary_on_the_pi() {
        assert_eq!(
            plan(&pi(100, 600), &link("wlan0")),
            [("wlan0".to_owned(), [50, 50])]
        );
        // Already applied: nothing to do, so re-applying is harmless.
        assert!(plan(&pi(100, 50), &link("wlan0")).is_empty());
        // Switching back to the cable restores Wi-Fi's own metric.
        assert_eq!(
            plan(&pi(100, 50), &link("eth0")),
            [("eth0".to_owned(), [50, 50]), ("wlan0".to_owned(), [600, 600])]
        );
        assert_eq!(
            plan(&pi(50, 600), &PrimaryLink::Automatic),
            [("eth0".to_owned(), [100, 100])]
        );
    }

    #[test]
    fn families_are_planned_and_restored_apart() {
        let mut links = pi(100, 600);
        links[0].profile = [100, 700];
        links[0].applied = [50, 50];
        // Back to automatic: each family returns to its own profile value.
        assert_eq!(
            plan(&links, &PrimaryLink::Automatic),
            [("eth0".to_owned(), [100, 700])]
        );
        // A difference in IPv6 alone is still a change.
        links[0].applied = [100, 50];
        assert_eq!(
            plan(&links, &PrimaryLink::Automatic),
            [("eth0".to_owned(), [100, 700])]
        );
        // The primary goes below the others in each family.
        links[0].applied = [100, 700];
        links[1].profile = [600, 20];
        links[1].applied = [600, 20];
        assert_eq!(plan(&links, &link("eth0")), [("eth0".to_owned(), [50, 19])]);
    }

    #[test]
    fn primary_goes_below_low_profiles() {
        let mut links = pi(100, 600);
        links[0].profile = [20, 20];
        links[0].applied = [20, 20];
        assert_eq!(plan(&links, &link("wlan0")), [("wlan0".to_owned(), [19, 19])]);
    }

    #[test]
    fn a_metric_zero_elsewhere_cannot_be_outranked() {
        let mut links = pi(100, 600);
        links[0].profile = [0, 100];
        links[0].applied = [0, 100];
        assert!(matches!(
            metric_plan(&links, &link("wlan0")),
            Err(DomainError::Conflict(_))
        ));
        // Automatic, or a primary that is the zero link itself, is fine.
        assert!(plan(&links, &PrimaryLink::Automatic).is_empty());
        assert_eq!(plan(&links, &link("eth0")), [("eth0".to_owned(), [50, 50])]);
    }

    #[test]
    fn default_profile_metrics() {
        let links = vec![
            LinkMetrics {
                name: "eth0".into(),
                kind: InterfaceKind::Ethernet,
                profile: [-1, -1],
                applied: [-1, -1],
            },
            LinkMetrics {
                name: "wlan0".into(),
                kind: InterfaceKind::Wifi,
                profile: [-1, -1],
                applied: [-1, -1],
            },
        ];
        assert_eq!(plan(&links, &link("wlan0")), [("wlan0".to_owned(), [50, 50])]);
        assert!(plan(&links, &PrimaryLink::Automatic).is_empty());
        // The primary link is not among the active links: others keep their profile.
        assert!(plan(&links, &link("usb0")).is_empty());
    }
}
