//! Use cases of the WireGuard VPN in Settings > Remote access: read the
//! state, set the server up, and add, switch, remove and export devices
//! (`docs/features/wireguard.md`).

mod client_file;
mod configure_server;
mod create_client;
mod delete_client;
#[cfg(test)]
mod fakes;
mod get_wireguard;
mod install_tools;
mod neighbours;
mod set_client_enabled;

use std::sync::Arc;

use futures_util::lock::{Mutex, MutexGuard};
use lar_domain::DomainError;
use lar_domain::apps::{ContainerEngine, HostPorts};
use lar_domain::wireguard::{Ipv4Net, KeyMaker, StoredServer, WireguardHost, WireguardStore, server_config};

pub use client_file::{ClientFile, GetClientFile};
pub use configure_server::{ConfigureServer, ServerInput};
pub use create_client::CreateClient;
pub use delete_client::DeleteClient;
pub use get_wireguard::{ClientView, GetWireguard, WireguardOverview};
pub use install_tools::InstallWireguardTools;
pub use set_client_enabled::SetClientEnabled;

/// What every WireGuard use case works with. Cloning shares the lock, so the
/// composition root builds one and hands out clones: one change at a time,
/// from the database read to the interface agreeing with it.
#[derive(Clone)]
pub struct Wireguard {
    pub store: Arc<dyn WireguardStore>,
    pub host: Arc<dyn WireguardHost>,
    pub keys: Arc<dyn KeyMaker>,
    /// Sockets in use on the machine, to keep the port free of clashes.
    pub ports: Arc<dyn HostPorts>,
    /// Containers, to find other WireGuard servers (wg-easy) and their ports.
    pub engine: Arc<dyn ContainerEngine>,
    lock: Arc<Mutex<()>>,
}

impl std::fmt::Debug for Wireguard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Wireguard").finish_non_exhaustive()
    }
}

impl Wireguard {
    pub fn new(
        store: Arc<dyn WireguardStore>,
        host: Arc<dyn WireguardHost>,
        keys: Arc<dyn KeyMaker>,
        ports: Arc<dyn HostPorts>,
        engine: Arc<dyn ContainerEngine>,
    ) -> Self {
        Self {
            store,
            host,
            keys,
            ports,
            engine,
            lock: Arc::default(),
        }
    }

    async fn turn(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().await
    }

    /// The server, or 409 `wireguard_not_configured` before the first setup.
    async fn server(&self) -> Result<StoredServer, DomainError> {
        self.store
            .server()
            .await?
            .ok_or_else(|| DomainError::conflict("wireguard_not_configured", "set the VPN server up first"))
    }

    /// Makes the interface match the database after a device changed: the
    /// new peers go in live while the server is on; nothing runs while it is off.
    async fn sync_peers(&self, server: &StoredServer) -> Result<(), DomainError> {
        if !server.enabled {
            return Ok(());
        }
        let clients = self.store.clients().await?;
        let running = self.host.link().await?.running;
        self.host.apply(&server_config(server, &clients), !running).await
    }

    /// Home networks devices reach when not all traffic goes through the VPN.
    async fn lan(&self) -> Result<Vec<Ipv4Net>, DomainError> {
        let mut nets: Vec<Ipv4Net> = self
            .host
            .routes()
            .await?
            .into_iter()
            .filter(|r| r.is_lan())
            .map(|r| r.net)
            .collect();
        nets.sort_by_key(|n| (u32::from(n.addr()), n.prefix()));
        nets.dedup();
        Ok(nets)
    }
}
