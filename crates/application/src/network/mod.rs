/// Debug output that names the use case without its ports.
macro_rules! opaque_debug {
    ($t:ident) => {
        impl std::fmt::Debug for $t {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct(stringify!($t)).finish_non_exhaustive()
            }
        }
    };
}

mod change_coordinator;
mod confirm_change;
mod connect_wifi;
mod disconnect_wifi;
mod forget_wifi;
mod get_dns;
mod get_network_status;
mod list_wifi_networks;
mod reapply_primary_link;
mod scan_wifi;
mod set_dns;
mod set_primary_link;
mod set_wifi_enabled;

#[cfg(test)]
mod dns_fakes;
#[cfg(test)]
mod fakes;

pub use change_coordinator::{ChangeCoordinator, ROLLBACK_AFTER, Reservation};
pub use confirm_change::ConfirmChange;
pub use connect_wifi::ConnectWifi;
pub use disconnect_wifi::DisconnectWifi;
pub use forget_wifi::{ForgetWifi, Forgotten};
pub use get_dns::{DnsStatus, GetDns};
pub use get_network_status::{GetNetworkStatus, NetworkStatus};
pub use list_wifi_networks::ListWifiNetworks;
pub use reapply_primary_link::{Reapplied, ReapplyPrimaryLink};
pub use scan_wifi::ScanWifi;
pub use set_dns::SetDns;
pub use set_primary_link::SetPrimaryLink;
pub use set_wifi_enabled::SetWifiEnabled;

use lar_domain::DomainError;
use lar_domain::network::{InterfaceKind, InterfaceName, NetworkInterface, NetworkSnapshot};

/// The Wi-Fi devices, or `Unavailable` if the machine has none.
fn wifi_devices(snapshot: &NetworkSnapshot) -> Result<Vec<InterfaceName>, DomainError> {
    let names: Vec<_> = snapshot.wifi().map(|i| i.name.clone()).collect();
    if names.is_empty() {
        return Err(DomainError::Unavailable("Wi-Fi"));
    }
    Ok(names)
}

fn is_wifi(i: &NetworkInterface) -> bool {
    i.kind == InterfaceKind::Wifi
}

/// Refuses a change that would take down every link with a default route.
fn refuse_if_only_link_is_wifi(snapshot: &NetworkSnapshot) -> Result<(), DomainError> {
    if snapshot.only_routes_through(is_wifi) {
        return Err(DomainError::conflict(
            "network_wifi_only_uplink",
            "Wi-Fi is the server's only connection to the network; connect another one first",
        ));
    }
    Ok(())
}
