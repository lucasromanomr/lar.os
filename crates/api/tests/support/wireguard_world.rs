//! In-memory ports for the WireGuard route tests.

use std::collections::BTreeSet;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lar_application::wireguard::Wireguard;
use lar_domain::DomainError;
use lar_domain::apps::{
    AppContainer, ComposeProject, ContainerAction, ContainerEngine, ContainerState, ContainerUsage,
    HostPorts, LogLines, LogQuery, PublishedPort,
};
use lar_domain::wireguard::{
    ClientName, ForeignTunnel, HostRoute, Ipv4Net, KeyMaker, KeyPair, PublicKey, SecretKey, ServerConfig,
    StoredServer, WgClient, WgClientId, WireguardHost, WireguardLink, WireguardStore,
};
use time::OffsetDateTime;

#[derive(Default)]
pub struct Store {
    server: Mutex<Option<StoredServer>>,
    clients: Mutex<Vec<WgClient>>,
}

fn missing() -> DomainError {
    DomainError::NotFound("device".into())
}

#[async_trait]
impl WireguardStore for Store {
    async fn server(&self) -> Result<Option<StoredServer>, DomainError> {
        Ok(self.server.lock().unwrap().clone())
    }
    async fn save_server(&self, server: &StoredServer) -> Result<(), DomainError> {
        *self.server.lock().unwrap() = Some(server.clone());
        Ok(())
    }
    async fn clients(&self) -> Result<Vec<WgClient>, DomainError> {
        Ok(self.clients.lock().unwrap().clone())
    }
    async fn insert_client(
        &self,
        name: &ClientName,
        address: Ipv4Addr,
        keys: &KeyPair,
        preshared: &SecretKey,
    ) -> Result<WgClient, DomainError> {
        let mut list = self.clients.lock().unwrap();
        if list.iter().any(|c| c.name == *name) {
            return Err(DomainError::conflict("wireguard_client_name_taken", "taken"));
        }
        let client = WgClient {
            id: WgClientId(list.len() as i64 + 1),
            name: name.clone(),
            address,
            keys: keys.clone(),
            preshared: preshared.clone(),
            enabled: true,
            created_at: OffsetDateTime::UNIX_EPOCH,
        };
        list.push(client.clone());
        Ok(client)
    }
    async fn set_client_enabled(&self, id: WgClientId, enabled: bool) -> Result<(), DomainError> {
        let mut list = self.clients.lock().unwrap();
        list.iter_mut().find(|c| c.id == id).ok_or_else(missing)?.enabled = enabled;
        Ok(())
    }
    async fn delete_client(&self, id: WgClientId) -> Result<(), DomainError> {
        let mut list = self.clients.lock().unwrap();
        let before = list.len();
        list.retain(|c| c.id != id);
        if list.len() == before {
            Err(missing())
        } else {
            Ok(())
        }
    }
}

/// The machine: tools installed, LAN 192.168.8.0/24, records each call.
#[derive(Default)]
pub struct Host {
    pub link: Mutex<WireguardLink>,
    pub log: Mutex<Vec<String>>,
}

#[async_trait]
impl WireguardHost for Host {
    async fn tools_installed(&self) -> bool {
        true
    }
    async fn install_tools(&self) -> Result<(), DomainError> {
        Ok(())
    }
    async fn link(&self) -> Result<WireguardLink, DomainError> {
        Ok(self.link.lock().unwrap().clone())
    }
    async fn apply(&self, _: &ServerConfig, restart: bool) -> Result<(), DomainError> {
        self.log.lock().unwrap().push(format!("apply {restart}"));
        self.link.lock().unwrap().running = true;
        Ok(())
    }
    async fn stop(&self) -> Result<(), DomainError> {
        self.log.lock().unwrap().push("stop".into());
        *self.link.lock().unwrap() = WireguardLink::default();
        Ok(())
    }
    async fn foreign_interfaces(&self) -> Result<Vec<ForeignTunnel>, DomainError> {
        Ok(Vec::new())
    }
    async fn routes(&self) -> Result<Vec<HostRoute>, DomainError> {
        Ok(vec![HostRoute {
            interface: "eth0".into(),
            net: Ipv4Net::parse("192.168.8.0/24").unwrap(),
        }])
    }
}

#[derive(Default)]
struct Keys(AtomicU8);

impl KeyMaker for Keys {
    fn pair(&self) -> Result<KeyPair, DomainError> {
        let n = self.0.fetch_add(1, Ordering::SeqCst) + 1;
        Ok(KeyPair {
            private: SecretKey::from_bytes([n; 32]),
            public: PublicKey::from_bytes([n + 100; 32]),
        })
    }
    fn preshared(&self) -> Result<SecretKey, DomainError> {
        Ok(SecretKey::from_bytes([0; 32]))
    }
}

struct Ports;

#[async_trait]
impl HostPorts for Ports {
    async fn taken(&self) -> Result<BTreeSet<u16>, DomainError> {
        Ok(BTreeSet::from([51821]))
    }
}

/// wg-easy on 51820/udp.
struct Docker;

#[async_trait]
impl ContainerEngine for Docker {
    async fn list_containers(&self) -> Result<Vec<AppContainer>, DomainError> {
        Ok(vec![AppContainer {
            id: "1".into(),
            name: "lar-wireguard".into(),
            project: None,
            service: None,
            image: "ghcr.io/wg-easy/wg-easy:14".into(),
            state: ContainerState::Running,
            status: String::new(),
            ports: vec![PublishedPort {
                host_port: 51820,
                container_port: 51820,
                protocol: "udp".into(),
            }],
        }])
    }
    async fn control(&self, _: &ComposeProject, _: ContainerAction) -> Result<(), DomainError> {
        unreachable!()
    }
    async fn logs(&self, _: &ComposeProject, _: LogQuery) -> Result<LogLines, DomainError> {
        unreachable!()
    }
    async fn stats(&self, _: &ComposeProject) -> Result<Vec<ContainerUsage>, DomainError> {
        unreachable!()
    }
}

/// The feature over the fakes, with access to the host's log.
pub fn world() -> (Wireguard, Arc<Host>) {
    let host = Arc::new(Host::default());
    let wg = Wireguard::new(
        Arc::new(Store::default()),
        host.clone(),
        Arc::new(Keys::default()),
        Arc::new(Ports),
        Arc::new(Docker),
    );
    (wg, host)
}
