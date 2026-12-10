use std::collections::{HashMap, HashSet};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::network::{
    CHANGE_LIMIT, InterfaceKind, InterfaceName, NetworkControl, NetworkInterface, NetworkSnapshot,
    PrimaryLink, Ssid, WifiBand, WifiNetwork, WifiPassword, WifiSecurity,
};
use zbus::{ObjectPath, OwnedObjectPath, OwnedVariant, Variant};

use super::nm_bus::{
    IFACE_ACTIVE, IFACE_CONNECTION, IFACE_DEVICE, IFACE_SETTINGS, IFACE_WIRELESS, NM, NM_PATH, NO_PATH,
    NmBus, Props, SETTINGS_PATH, Settings, prop, setting,
};
use super::nm_mapping::{
    ACTIVE_ACTIVATED, ACTIVE_DEACTIVATED, DEVICE_ACTIVATED, FAMILIES, LinkMetrics, interface_kind, is_listed,
    key_mgmt, link_state, metric_plan, primary_interface, security,
};

const IFACE_IP4: &str = "org.freedesktop.NetworkManager.IP4Config";
const IFACE_IP6: &str = "org.freedesktop.NetworkManager.IP6Config";
const IFACE_AP: &str = "org.freedesktop.NetworkManager.AccessPoint";

/// How long a Wi-Fi join may take before it counts as failed (wrong password, out of range).
const ACTIVATION_TIMEOUT: Duration = Duration::from_secs(30);
const ACTIVATION_POLL: Duration = Duration::from_millis(500);

/// Gives a change up once [`CHANGE_LIMIT`] passes. Dropping the future sends
/// nothing more, so no call reaches NetworkManager after its restore point
/// rolled back; a call already sent lands before that and is undone with it.
async fn within_limit<F>(change: F) -> Result<(), DomainError>
where
    F: Future<Output = Result<(), DomainError>>,
{
    tokio::time::timeout(CHANGE_LIMIT, change)
        .await
        .unwrap_or(Err(DomainError::Unavailable("NetworkManager")))
}

/// `NetworkControl` over NetworkManager's D-Bus API.
///
/// Secrets: the Wi-Fi password only travels inside the D-Bus message body. zbus is
/// built without its `tracing` feature and nothing here logs a body, so it never
/// reaches a log.
#[derive(Debug, Clone, Default)]
pub struct NetworkManagerControl {
    bus: NmBus,
}

/// A device path with the properties every operation needs.
struct Device {
    path: OwnedObjectPath,
    props: Props,
}

impl Device {
    fn name(&self) -> String {
        prop(&self.props, "Interface").unwrap_or_default()
    }
    fn device_type(&self) -> u32 {
        prop(&self.props, "DeviceType").unwrap_or(0)
    }
    fn state(&self) -> u32 {
        prop(&self.props, "State").unwrap_or(0)
    }
    fn object(&self, name: &str) -> Option<OwnedObjectPath> {
        prop::<OwnedObjectPath>(&self.props, name).filter(|p| p.as_str() != NO_PATH)
    }
}

/// Addresses, gateway and default-route metric of one IP config object.
#[derive(Default)]
struct IpInfo {
    addresses: Vec<String>,
    gateway: Option<String>,
    default_metric: Option<u32>,
}

impl NetworkManagerControl {
    pub fn new(bus: NmBus) -> Self {
        Self { bus }
    }

    async fn devices(&self) -> Result<Vec<Device>, DomainError> {
        let mut out = Vec::new();
        for path in self.bus.devices().await? {
            let props = self.bus.get_all(path.as_str(), IFACE_DEVICE).await?;
            out.push(Device { path, props });
        }
        Ok(out)
    }

    async fn wifi_device(&self) -> Result<Device, DomainError> {
        self.devices()
            .await?
            .into_iter()
            .find(|d| interface_kind(d.device_type()) == InterfaceKind::Wifi)
            .ok_or(DomainError::Unavailable("Wi-Fi"))
    }

    async fn ip_info(
        &self,
        path: Option<OwnedObjectPath>,
        iface: &str,
        default_dest: &str,
    ) -> Result<IpInfo, DomainError> {
        let Some(path) = path else {
            return Ok(IpInfo::default());
        };
        let props = match self.bus.get_all(path.as_str(), iface).await {
            Ok(props) => props,
            // The config vanished (device going down mid-read): NetworkManager answers
            // "no such object", which `map_err` reads as `Unavailable`.
            Err(DomainError::Unavailable(_) | DomainError::NotFound(_)) => return Ok(IpInfo::default()),
            // Anything else (a timeout) must not read as "no gateway": the use cases
            // decide from it whether cutting a link would lock the user out.
            Err(e) => return Err(e),
        };
        let entries = |name| prop::<Vec<HashMap<String, OwnedVariant>>>(&props, name).unwrap_or_default();
        let addresses = entries("AddressData")
            .iter()
            .filter_map(|a| {
                Some(format!(
                    "{}/{}",
                    prop::<String>(a, "address")?,
                    prop::<u32>(a, "prefix")?
                ))
            })
            .collect();
        let default_metric = entries("RouteData")
            .iter()
            .filter(|r| {
                prop::<u32>(r, "prefix") == Some(0)
                    && prop::<String>(r, "dest").as_deref() == Some(default_dest)
            })
            .filter_map(|r| prop::<u32>(r, "metric"))
            .min();
        let gateway = prop::<String>(&props, "Gateway").filter(|g| !g.is_empty());
        Ok(IpInfo {
            addresses,
            gateway,
            default_metric,
        })
    }

    /// Saved Wi-Fi profiles: (settings path, SSID bytes).
    async fn wifi_profiles(&self) -> Result<Vec<(OwnedObjectPath, Vec<u8>)>, DomainError> {
        let paths: Vec<OwnedObjectPath> = self
            .bus
            .call(SETTINGS_PATH, IFACE_SETTINGS, "ListConnections", &())
            .await?;
        let mut out = Vec::new();
        for path in paths {
            let settings: Settings = self
                .bus
                .call(path.as_str(), IFACE_CONNECTION, "GetSettings", &())
                .await?;
            if let Some(ssid) = setting::<Vec<u8>>(&settings, "802-11-wireless", "ssid") {
                out.push((path, ssid));
            }
        }
        Ok(out)
    }

    /// Waits until an activation finishes; a join that drops back is a failure.
    async fn wait_activated(&self, active: &OwnedObjectPath) -> Result<(), DomainError> {
        let deadline = tokio::time::Instant::now() + ACTIVATION_TIMEOUT;
        loop {
            let state = match self.bus.get::<u32>(active.as_str(), IFACE_ACTIVE, "State").await {
                Ok(state) => state,
                // The object disappears once the activation is torn down.
                Err(DomainError::Unavailable(what)) => return Err(DomainError::Unavailable(what)),
                Err(_) => ACTIVE_DEACTIVATED,
            };
            match state {
                ACTIVE_ACTIVATED => return Ok(()),
                ACTIVE_DEACTIVATED => {
                    return Err(DomainError::Invalid(
                        "could not join the network; check the password and the signal".into(),
                    ));
                }
                _ if tokio::time::Instant::now() >= deadline => {
                    return Err(DomainError::Invalid("the network did not answer in time".into()));
                }
                _ => tokio::time::sleep(ACTIVATION_POLL).await,
            }
        }
    }

    /// Current metrics of one active device, or `None` if it has no active connection.
    async fn link_metrics(
        &self,
        device: &Device,
    ) -> Result<Option<(LinkMetrics, Settings, u64)>, DomainError> {
        if device.state() != DEVICE_ACTIVATED {
            return Ok(None);
        }
        let Some(active) = device.object("ActiveConnection") else {
            return Ok(None);
        };
        let profile_path: OwnedObjectPath = self.bus.get(active.as_str(), IFACE_ACTIVE, "Connection").await?;
        let profile: Settings = self
            .bus
            .call(profile_path.as_str(), IFACE_CONNECTION, "GetSettings", &())
            .await?;
        let (applied, version): (Settings, u64) = self
            .bus
            .call(
                device.path.as_str(),
                IFACE_DEVICE,
                "GetAppliedConnection",
                &(0u32,),
            )
            .await?;
        let metrics = LinkMetrics {
            name: device.name(),
            kind: interface_kind(device.device_type()),
            profile: FAMILIES.map(|f| setting::<i64>(&profile, f, "route-metric").unwrap_or(-1)),
            applied: FAMILIES.map(|f| setting::<i64>(&applied, f, "route-metric").unwrap_or(-1)),
        };
        Ok(Some((metrics, applied, version)))
    }
}

#[async_trait]
impl NetworkControl for NetworkManagerControl {
    async fn snapshot(&self) -> Result<NetworkSnapshot, DomainError> {
        let wifi_enabled: bool = self.bus.get(NM_PATH, NM, "WirelessEnabled").await?;
        let mut rows = Vec::new();
        for device in self.devices().await? {
            if !is_listed(device.device_type(), device.state()) {
                continue;
            }
            let v4 = self
                .ip_info(device.object("Ip4Config"), IFACE_IP4, "0.0.0.0")
                .await?;
            let v6 = self.ip_info(device.object("Ip6Config"), IFACE_IP6, "::").await?;
            let connection = match device.object("ActiveConnection") {
                Some(active) => self
                    .bus
                    .get::<String>(active.as_str(), IFACE_ACTIVE, "Id")
                    .await
                    .ok(),
                None => None,
            };
            let Ok(name) = InterfaceName::parse(&device.name()) else {
                continue;
            };
            let iface = NetworkInterface {
                name,
                kind: interface_kind(device.device_type()),
                state: link_state(device.state()),
                mac: prop::<String>(&device.props, "HwAddress").filter(|m| !m.is_empty()),
                ipv4: v4.addresses,
                ipv6: v6.addresses,
                gateway: v4.gateway.or(v6.gateway),
                connection,
                is_primary: false,
            };
            rows.push((iface, v4.default_metric, v6.default_metric));
        }
        let routes = |family: fn(&(NetworkInterface, Option<u32>, Option<u32>)) -> Option<u32>| -> Vec<_> {
            rows.iter()
                .map(|row| {
                    (
                        row.0.name.as_str(),
                        family(row).filter(|_| row.0.has_default_route()),
                    )
                })
                .collect()
        };
        // IPv4 decides; an IPv6-only network falls back to its default routes.
        let primary = primary_interface(&routes(|r| r.1))
            .or_else(|| primary_interface(&routes(|r| r.2)))
            .map(str::to_owned);
        let interfaces = rows
            .into_iter()
            .map(|(mut i, _, _)| {
                i.is_primary = primary.as_deref() == Some(i.name.as_str());
                i
            })
            .collect();
        Ok(NetworkSnapshot {
            interfaces,
            wifi_enabled,
        })
    }

    async fn request_scan(&self) -> Result<(), DomainError> {
        let device = self.wifi_device().await?;
        let options: HashMap<&str, Variant<'_>> = HashMap::new();
        self.bus
            .call_unit(device.path.as_str(), IFACE_WIRELESS, "RequestScan", &(options,))
            .await
            .map_err(|e| match e {
                // Asked again while a scan runs, or the radio is off.
                DomainError::Invalid(_) => DomainError::Conflict("Wi-Fi cannot scan right now".into()),
                other => other,
            })
    }

    async fn wifi_networks(&self) -> Result<Vec<WifiNetwork>, DomainError> {
        let device = self.wifi_device().await?;
        let in_use: Option<OwnedObjectPath> = self
            .bus
            .get::<OwnedObjectPath>(device.path.as_str(), IFACE_WIRELESS, "ActiveAccessPoint")
            .await
            .ok()
            .filter(|p| p.as_str() != NO_PATH);
        let known: HashSet<Vec<u8>> = self.wifi_profiles().await?.into_iter().map(|(_, s)| s).collect();
        let aps: Vec<OwnedObjectPath> = self
            .bus
            .call(device.path.as_str(), IFACE_WIRELESS, "GetAllAccessPoints", &())
            .await?;
        let mut out = Vec::new();
        for ap in aps {
            // An access point can vanish between the list and the read.
            let Ok(props) = self.bus.get_all(ap.as_str(), IFACE_AP).await else {
                continue;
            };
            let raw_ssid: Vec<u8> = prop(&props, "Ssid").unwrap_or_default();
            let Ok(ssid) = Ssid::from_bytes(raw_ssid) else {
                continue; // hidden network
            };
            let frequency_mhz: u32 = prop(&props, "Frequency").unwrap_or(0);
            out.push(WifiNetwork {
                known: known.contains(ssid.as_bytes()),
                ssid,
                signal_percent: prop::<u8>(&props, "Strength").unwrap_or(0).min(100),
                security: security(
                    prop(&props, "Flags").unwrap_or(0),
                    prop(&props, "WpaFlags").unwrap_or(0),
                    prop(&props, "RsnFlags").unwrap_or(0),
                ),
                frequency_mhz,
                band: WifiBand::from_mhz(frequency_mhz),
                in_use: in_use.as_ref() == Some(&ap),
            });
        }
        Ok(out)
    }

    async fn connect_wifi(
        &self,
        ssid: &Ssid,
        password: Option<&WifiPassword>,
        hidden: bool,
    ) -> Result<(), DomainError> {
        within_limit(async {
            let device = self.wifi_device().await?;
            let no_object = ObjectPath::try_from(NO_PATH).map_err(super::nm_bus::map_err)?;
            let saved = self
                .wifi_profiles()
                .await?
                .into_iter()
                .find(|(_, s)| s.as_slice() == ssid.as_bytes());
            let active: OwnedObjectPath = if let Some((profile, _)) = saved {
                self.bus
                    .call(
                        NM_PATH,
                        NM,
                        "ActivateConnection",
                        &(&*profile, &*device.path, &no_object),
                    )
                    .await?
            } else {
                // The strongest access point with this name, so NetworkManager can read its security.
                let mut best: Option<(OwnedObjectPath, u8, WifiSecurity)> = None;
                if !hidden {
                    let aps: Vec<OwnedObjectPath> = self
                        .bus
                        .call(device.path.as_str(), IFACE_WIRELESS, "GetAllAccessPoints", &())
                        .await?;
                    for ap in aps {
                        let Ok(props) = self.bus.get_all(ap.as_str(), IFACE_AP).await else {
                            continue;
                        };
                        if prop::<Vec<u8>>(&props, "Ssid").as_deref() != Some(ssid.as_bytes()) {
                            continue;
                        }
                        let strength = prop::<u8>(&props, "Strength").unwrap_or(0);
                        let sec = security(
                            prop(&props, "Flags").unwrap_or(0),
                            prop(&props, "WpaFlags").unwrap_or(0),
                            prop(&props, "RsnFlags").unwrap_or(0),
                        );
                        if best.as_ref().is_none_or(|(_, s, _)| strength > *s) {
                            best = Some((ap, strength, sec));
                        }
                    }
                }
                let mut connection: HashMap<&str, Variant<'_>> = HashMap::new();
                connection.insert("id", Variant::from(ssid.to_display()));
                connection.insert("type", Variant::from("802-11-wireless"));
                let mut wireless: HashMap<&str, Variant<'_>> = HashMap::new();
                wireless.insert("ssid", Variant::from(ssid.as_bytes().to_vec()));
                wireless.insert("mode", Variant::from("infrastructure"));
                if hidden {
                    wireless.insert("hidden", Variant::from(true));
                }
                let mut settings: HashMap<&str, HashMap<&str, Variant<'_>>> = HashMap::new();
                settings.insert("connection", connection);
                settings.insert("802-11-wireless", wireless);
                if let Some(password) = password {
                    let mut sec: HashMap<&str, Variant<'_>> = HashMap::new();
                    sec.insert("key-mgmt", Variant::from(key_mgmt(best.as_ref().map(|b| b.2))));
                    sec.insert("psk", Variant::from(password.expose()));
                    settings.insert("802-11-wireless-security", sec);
                }
                let specific = match &best {
                    Some((ap, _, _)) => &**ap,
                    None => &no_object,
                };
                let (_profile, active): (OwnedObjectPath, OwnedObjectPath) = self
                    .bus
                    .call(
                        NM_PATH,
                        NM,
                        "AddAndActivateConnection",
                        &(settings, &*device.path, specific),
                    )
                    .await?;
                active
            };
            self.wait_activated(&active).await
        })
        .await
    }

    async fn disconnect_wifi(&self) -> Result<(), DomainError> {
        within_limit(async {
            let device = self.wifi_device().await?;
            self.bus
                .call_unit(device.path.as_str(), IFACE_DEVICE, "Disconnect", &())
                .await
                .map_err(|e| match e {
                    DomainError::Invalid(_) => DomainError::Conflict("Wi-Fi is not connected".into()),
                    other => other,
                })
        })
        .await
    }

    async fn forget_wifi(&self, ssid: &Ssid) -> Result<(), DomainError> {
        within_limit(async {
            let matching: Vec<_> = self
                .wifi_profiles()
                .await?
                .into_iter()
                .filter(|(_, s)| s.as_slice() == ssid.as_bytes())
                .collect();
            if matching.is_empty() {
                return Err(DomainError::NotFound("saved Wi-Fi network".into()));
            }
            for (path, _) in matching {
                self.bus
                    .call_unit(path.as_str(), IFACE_CONNECTION, "Delete", &())
                    .await?;
            }
            Ok(())
        })
        .await
    }

    async fn set_wifi_enabled(&self, enabled: bool) -> Result<(), DomainError> {
        within_limit(async {
            self.bus
                .set(NM_PATH, NM, "WirelessEnabled", Variant::from(enabled))
                .await
        })
        .await
    }

    async fn apply_primary(&self, link: &PrimaryLink) -> Result<(), DomainError> {
        within_limit(async {
            let mut active = Vec::new();
            for device in self.devices().await? {
                if let Some((metrics, applied, version)) = self.link_metrics(&device).await? {
                    active.push((device, metrics, applied, version));
                }
            }
            let links: Vec<_> = active.iter().map(|(_, m, _, _)| m.clone()).collect();
            for (name, metrics) in metric_plan(&links, link)? {
                let Some((device, _, applied, version)) = active.iter().find(|(_, m, _, _)| m.name == name)
                else {
                    continue;
                };
                let mut applied: HashMap<&str, HashMap<&str, Variant<'_>>> = applied
                    .iter()
                    .map(|(group, fields)| {
                        let fields = fields
                            .iter()
                            .filter_map(|(k, v)| Some((k.as_str(), Variant::from(v.try_clone().ok()?))))
                            .collect();
                        (group.as_str(), fields)
                    })
                    .collect();
                for (family, metric) in FAMILIES.into_iter().zip(metrics) {
                    applied
                        .entry(family)
                        .or_default()
                        .insert("route-metric", Variant::from(metric));
                }
                // Runtime only: the saved profile (netplan's, under /run) stays as it is.
                self.bus
                    .call_unit(
                        device.path.as_str(),
                        IFACE_DEVICE,
                        "Reapply",
                        &(applied, *version, 0u32),
                    )
                    .await?;
            }
            Ok(())
        })
        .await
    }
}
