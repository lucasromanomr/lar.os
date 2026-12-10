//! Shared plumbing for the NetworkManager adapters: one lazily opened
//! system-bus connection, typed calls and error mapping.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use lar_domain::DomainError;
use tokio::sync::OnceCell;
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant};

pub const NM: &str = "org.freedesktop.NetworkManager";
pub const NM_PATH: &str = "/org/freedesktop/NetworkManager";
pub const SETTINGS_PATH: &str = "/org/freedesktop/NetworkManager/Settings";
pub const IFACE_DEVICE: &str = "org.freedesktop.NetworkManager.Device";
pub const IFACE_WIRELESS: &str = "org.freedesktop.NetworkManager.Device.Wireless";
pub const IFACE_SETTINGS: &str = "org.freedesktop.NetworkManager.Settings";
pub const IFACE_CONNECTION: &str = "org.freedesktop.NetworkManager.Settings.Connection";
pub const IFACE_ACTIVE: &str = "org.freedesktop.NetworkManager.Connection.Active";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// Every method call gives up after this; a stuck NetworkManager must not hang a request.
const CALL_TIMEOUT: Duration = Duration::from_secs(10);

/// What NetworkManager calls the "no object" path.
pub const NO_PATH: &str = "/";

/// A profile as `GetSettings` / `GetAppliedConnection` return it: `a{sa{sv}}`.
pub type Settings = HashMap<String, HashMap<String, OwnedVariant>>;
pub type Props = HashMap<String, OwnedVariant>;

/// Cheap to clone; all clones share one connection, opened on first use. A
/// failed attempt is not cached, so the next request tries again (NetworkManager
/// or the bus may start later).
#[derive(Debug, Clone, Default)]
pub struct NmBus {
    conn: Arc<OnceCell<Connection>>,
}

impl NmBus {
    pub async fn connection(&self) -> Result<&Connection, DomainError> {
        self.conn
            .get_or_try_init(|| async {
                let build = zbus::connection::Builder::system()
                    .method_timeout(CALL_TIMEOUT)
                    .build();
                match tokio::time::timeout(CALL_TIMEOUT, build).await {
                    Ok(Ok(conn)) => Ok(conn),
                    // No system bus at all (containers, some dev machines).
                    Ok(Err(_)) | Err(_) => Err(DomainError::Unavailable("NetworkManager")),
                }
            })
            .await
    }

    /// Calls `method` on a NetworkManager object and decodes the reply.
    pub async fn call<B, R>(&self, path: &str, iface: &str, method: &str, body: &B) -> Result<R, DomainError>
    where
        B: serde::Serialize + zbus::DynamicType,
        R: for<'d> zbus::wire::DynamicDeserialize<'d>,
    {
        let conn = self.connection().await?;
        let reply = conn
            .call_method(Some(NM), path, Some(iface), method, body)
            .await
            .map_err(map_err)?;
        reply.body().deserialize().map_err(map_err)
    }

    /// Calls `method` and ignores whatever it returns.
    pub async fn call_unit<B>(
        &self,
        path: &str,
        iface: &str,
        method: &str,
        body: &B,
    ) -> Result<(), DomainError>
    where
        B: serde::Serialize + zbus::DynamicType,
    {
        let conn = self.connection().await?;
        conn.call_method(Some(NM), path, Some(iface), method, body)
            .await
            .map_err(map_err)?;
        Ok(())
    }

    pub async fn get_all(&self, path: &str, iface: &str) -> Result<Props, DomainError> {
        self.call(path, PROPERTIES, "GetAll", &(iface,)).await
    }

    pub async fn get<T>(&self, path: &str, iface: &str, name: &str) -> Result<T, DomainError>
    where
        T: TryFrom<Variant<'static>>,
        T::Error: Into<zbus::Error>,
    {
        let value: OwnedVariant = self.call(path, PROPERTIES, "Get", &(iface, name)).await?;
        Variant::from(value).downcast().map_err(map_err)
    }

    pub async fn set(
        &self,
        path: &str,
        iface: &str,
        name: &str,
        value: Variant<'_>,
    ) -> Result<(), DomainError> {
        self.call_unit(path, PROPERTIES, "Set", &(iface, name, value))
            .await
    }

    pub async fn devices(&self) -> Result<Vec<OwnedObjectPath>, DomainError> {
        self.call(NM_PATH, NM, "GetDevices", &()).await
    }

    pub async fn device_by_name(&self, name: &str) -> Result<OwnedObjectPath, DomainError> {
        self.call(NM_PATH, NM, "GetDeviceByIpIface", &(name,))
            .await
            .map_err(|e| match e {
                DomainError::Invalid(_) => DomainError::NotFound(format!("interface {name}")),
                other => other,
            })
    }
}

/// A property out of a `GetAll` map, if present and of the right type.
pub fn prop<T>(props: &Props, name: &str) -> Option<T>
where
    T: TryFrom<Variant<'static>>,
{
    let value = props.get(name)?.try_clone().ok()?;
    let value = Variant::from(value);
    match value {
        Variant::Variant(inner) => T::try_from(*inner).ok(),
        other => T::try_from(other).ok(),
    }
}

/// A field of one setting group (`ipv4.route-metric`, `802-11-wireless.ssid`).
pub fn setting<T>(settings: &Settings, group: &str, key: &str) -> Option<T>
where
    T: TryFrom<Variant<'static>>,
{
    prop(settings.get(group)?, key)
}

/// D-Bus errors in domain words. NetworkManager missing → `Unavailable`; bad
/// arguments (unknown device, missing checkpoint) → `Invalid`, which callers
/// refine; everything else is an outside failure, logged by the API layer.
pub fn map_err(e: zbus::Error) -> DomainError {
    if let zbus::Error::MethodError(name, _, _) = &e {
        let name = name.as_str();
        if matches!(
            name,
            "org.freedesktop.DBus.Error.ServiceUnknown"
                | "org.freedesktop.DBus.Error.NameHasNoOwner"
                | "org.freedesktop.DBus.Error.UnknownMethod"
        ) {
            return DomainError::Unavailable("NetworkManager");
        }
        if name.ends_with(".InvalidArguments") || name.ends_with(".UnknownDevice") {
            return DomainError::Invalid(e.to_string());
        }
    }
    DomainError::external("NetworkManager", e)
}

#[cfg(test)]
mod tests {
    //! Encodes real D-Bus message bodies and decodes them the way the adapters do,
    //! so the type conversions are checked without a running NetworkManager.
    use super::*;

    fn round_trip<B, R>(body: &B) -> R
    where
        B: serde::Serialize + zbus::DynamicType,
        R: for<'d> zbus::wire::DynamicDeserialize<'d>,
    {
        let msg = zbus::Message::method_call("/test", "Reply").build(body).unwrap();
        msg.body().deserialize().unwrap()
    }

    #[test]
    fn ip_config_properties_decode() {
        let address: HashMap<&str, Variant<'_>> = HashMap::from([
            ("address", Variant::from("192.168.8.181")),
            ("prefix", Variant::from(24u32)),
        ]);
        let route: HashMap<&str, Variant<'_>> = HashMap::from([
            ("dest", Variant::from("0.0.0.0")),
            ("prefix", Variant::from(0u32)),
            ("metric", Variant::from(100u32)),
        ]);
        let body: HashMap<&str, Variant<'_>> = HashMap::from([
            ("AddressData", Variant::from(vec![address])),
            ("RouteData", Variant::from(vec![route])),
            ("Gateway", Variant::from("192.168.8.1")),
            ("Ssid", Variant::from(b"Casa".to_vec())),
            ("Strength", Variant::from(70u8)),
        ]);
        let props: Props = round_trip(&(body,));
        let addresses = prop::<Vec<HashMap<String, OwnedVariant>>>(&props, "AddressData").unwrap();
        assert_eq!(prop::<String>(&addresses[0], "address").unwrap(), "192.168.8.181");
        assert_eq!(prop::<u32>(&addresses[0], "prefix"), Some(24));
        let routes = prop::<Vec<HashMap<String, OwnedVariant>>>(&props, "RouteData").unwrap();
        assert_eq!(prop::<u32>(&routes[0], "metric"), Some(100));
        assert_eq!(prop::<String>(&props, "Gateway").unwrap(), "192.168.8.1");
        assert_eq!(prop::<Vec<u8>>(&props, "Ssid").unwrap(), b"Casa");
        assert_eq!(prop::<u8>(&props, "Strength"), Some(70));
        // Wrong type or missing reads as absent, never panics.
        assert_eq!(prop::<u32>(&props, "Gateway"), None);
        assert_eq!(prop::<u32>(&props, "Nope"), None);
    }

    #[test]
    fn connection_settings_decode() {
        let wireless: HashMap<&str, Variant<'_>> = HashMap::from([("ssid", Variant::from(b"Casa".to_vec()))]);
        let ipv4: HashMap<&str, Variant<'_>> = HashMap::from([("route-metric", Variant::from(600i64))]);
        let body: HashMap<&str, HashMap<&str, Variant<'_>>> =
            HashMap::from([("802-11-wireless", wireless), ("ipv4", ipv4)]);
        let (settings, version): (Settings, u64) = round_trip(&(body, 7u64));
        assert_eq!(version, 7);
        assert_eq!(
            setting::<Vec<u8>>(&settings, "802-11-wireless", "ssid").unwrap(),
            b"Casa"
        );
        assert_eq!(setting::<i64>(&settings, "ipv4", "route-metric"), Some(600));
        assert_eq!(setting::<i64>(&settings, "ipv6", "route-metric"), None);
    }

    #[test]
    fn property_get_reply_decodes() {
        let value: OwnedVariant = round_trip(&(Variant::from(true),));
        assert!(Variant::from(value).downcast::<bool>().unwrap());
        let path: OwnedVariant = round_trip(&(Variant::from(object_path("/org/x/1")),));
        let path: zbus::OwnedObjectPath = Variant::from(path).downcast().unwrap();
        assert_eq!(path.as_str(), "/org/x/1");
    }

    fn object_path(p: &str) -> zbus::ObjectPath<'_> {
        zbus::ObjectPath::try_from(p).unwrap()
    }
}
