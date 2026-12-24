//! The network feature: Wi-Fi and cable through NetworkManager, and DNS.

use std::sync::Arc;

use lar_api::network::{DnsState, NetworkState};
use lar_application::network::{
    ChangeCoordinator, ConfirmChange, ConnectWifi, DisconnectWifi, ForgetWifi, GetDns, GetNetworkStatus,
    ListWifiNetworks, ReapplyPrimaryLink, ScanWifi, SetDns, SetPrimaryLink, SetWifiEnabled,
};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::auth::{OsTokenSource, SystemClock};
use lar_infrastructure::network::{
    NetworkManagerCheckpoints, NetworkManagerControl, NetworkManagerDns, NmBus, SqlitePrimaryLinkStore,
    UdpDnsProbe,
};
use tokio_util::sync::CancellationToken;

/// Builds both states and starts keeping the chosen main connection in place.
pub fn build(db: SqlitePool, shutdown: &CancellationToken) -> (NetworkState, DnsState) {
    let nm = NmBus::default();
    let network_control = Arc::new(NetworkManagerControl::new(nm.clone()));
    let network_changes = ChangeCoordinator::new(
        Arc::new(NetworkManagerCheckpoints::new(nm.clone())),
        Arc::new(SqlitePrimaryLinkStore::new(db.clone())),
        Arc::new(SystemClock),
        Arc::new(OsTokenSource),
    );
    let network = NetworkState {
        status: GetNetworkStatus::new(network_control.clone(), network_changes.clone()),
        scan: ScanWifi::new(network_control.clone()),
        list_networks: ListWifiNetworks::new(network_control.clone()),
        connect: ConnectWifi::new(network_control.clone(), network_changes.clone()),
        disconnect: DisconnectWifi::new(network_control.clone(), network_changes.clone()),
        forget: ForgetWifi::new(network_control.clone(), network_changes.clone()),
        set_wifi_enabled: SetWifiEnabled::new(network_control.clone(), network_changes.clone()),
        set_primary: SetPrimaryLink::new(network_control.clone(), network_changes.clone()),
        confirm: ConfirmChange::new(network_changes.clone()),
    };
    let dns_settings = Arc::new(NetworkManagerDns::new(nm.clone()));
    let dns = DnsState {
        get: GetDns::new(dns_settings.clone()),
        set: SetDns::new(dns_settings, Arc::new(UdpDnsProbe::default())),
    };
    tokio::spawn(crate::network_watch::keep_primary_link(
        ReapplyPrimaryLink::new(network_control, network_changes),
        nm,
        shutdown.clone(),
    ));
    (network, dns)
}
