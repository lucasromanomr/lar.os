//! Composition of the WireGuard feature: the host's tools, its database
//! tables and the neighbours it must not clash with.

use std::sync::Arc;

use lar_api::wireguard::WireguardState;
use lar_application::wireguard::{
    ConfigureServer, CreateClient, DeleteClient, GetClientFile, GetWireguard, InstallWireguardTools,
    SetClientEnabled, Wireguard,
};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::apps::{BollardEngine, ProcHostPorts};
use lar_infrastructure::wireguard::{SqliteWireguardStore, SystemWireguard, X25519Keys};

/// The feature's use cases, sharing one lock so changes run one at a time.
pub fn build(db: SqlitePool) -> WireguardState {
    let wg = Wireguard::new(
        Arc::new(SqliteWireguardStore::new(db)),
        Arc::new(SystemWireguard::default()),
        Arc::new(X25519Keys),
        Arc::new(ProcHostPorts::default()),
        Arc::new(BollardEngine::connect()),
    );
    WireguardState {
        get: GetWireguard::new(wg.clone()),
        configure: ConfigureServer::new(wg.clone()),
        install: InstallWireguardTools::new(wg.clone()),
        create_client: CreateClient::new(wg.clone()),
        set_client: SetClientEnabled::new(wg.clone()),
        delete_client: DeleteClient::new(wg.clone()),
        client_file: GetClientFile::new(wg),
    }
}
