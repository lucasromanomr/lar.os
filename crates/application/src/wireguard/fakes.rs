//! In-memory ports for the WireGuard use case tests.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{
    AppContainer, ComposeProject, ContainerAction, ContainerEngine, ContainerState, ContainerUsage,
    HostPorts, LogLines, LogQuery, PublishedPort,
};
use lar_domain::wireguard::{
    ClientName, ForeignTunnel, HostRoute, Ipv4Net, KeyMaker, KeyPair, PeerStats, PublicKey, SecretKey,
    ServerConfig, StoredServer, WgClient, WgClientId, WireguardHost, WireguardLink, WireguardStore,
};
use time::OffsetDateTime;

use super::{ConfigureServer, ServerInput, Wireguard};

#[derive(Default)]
pub struct Store {
    server: Mutex<Option<StoredServer>>,
    clients: Mutex<Vec<WgClient>>,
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
        let client = WgClient {
            id: WgClientId(list.iter().map(|c| c.id.0).max().unwrap_or(0) + 1),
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
        let c = list
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or_else(|| DomainError::NotFound("device".into()))?;
        c.enabled = enabled;
        Ok(())
    }
    async fn delete_client(&self, id: WgClientId) -> Result<(), DomainError> {
        let mut list = self.clients.lock().unwrap();
        let before = list.len();
        list.retain(|c| c.id != id);
        if list.len() == before {
            return Err(DomainError::NotFound("device".into()));
        }
        Ok(())
    }
}

/// The machine: records what LarOS asked of it.
pub struct Host {
    tools: AtomicBool,
    link: Mutex<WireguardLink>,
    log: Mutex<Vec<String>>,
    quick: Mutex<String>,
    sync: Mutex<String>,
}

impl Host {
    pub fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }
    pub fn last_sync(&self) -> String {
        self.sync.lock().unwrap().clone()
    }
    pub fn last_quick(&self) -> String {
        self.quick.lock().unwrap().clone()
    }
    pub fn no_tools(&self) {
        self.tools.store(false, Ordering::SeqCst);
    }
    pub fn traffic(&self, key: &PublicKey, rx: u64, tx: u64) {
        self.link.lock().unwrap().peers.push(PeerStats {
            public_key: *key,
            endpoint: Some("203.0.113.7:4321".into()),
            latest_handshake: Some(OffsetDateTime::UNIX_EPOCH),
            rx_bytes: rx,
            tx_bytes: tx,
        });
    }
}

#[async_trait]
impl WireguardHost for Host {
    async fn tools_installed(&self) -> bool {
        self.tools.load(Ordering::SeqCst)
    }
    async fn install_tools(&self) -> Result<(), DomainError> {
        self.log.lock().unwrap().push("install".into());
        self.tools.store(true, Ordering::SeqCst);
        Ok(())
    }
    async fn link(&self) -> Result<WireguardLink, DomainError> {
        Ok(self.link.lock().unwrap().clone())
    }
    async fn apply(&self, config: &ServerConfig, restart: bool) -> Result<(), DomainError> {
        let word = if restart { "apply restart" } else { "apply live" };
        self.log.lock().unwrap().push(word.into());
        *self.quick.lock().unwrap() = config.quick.clone();
        *self.sync.lock().unwrap() = config.sync.clone();
        let port = config
            .quick
            .lines()
            .find_map(|l| l.strip_prefix("ListenPort = "))
            .and_then(|p| p.parse().ok());
        let mut link = self.link.lock().unwrap();
        link.running = true;
        link.listen_port = port;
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
        Ok(vec![
            HostRoute {
                interface: "eth0".into(),
                net: Ipv4Net::parse("0.0.0.0/0").unwrap(),
            },
            HostRoute {
                interface: "eth0".into(),
                net: Ipv4Net::parse("192.168.8.0/24").unwrap(),
            },
            HostRoute {
                interface: "docker0".into(),
                net: Ipv4Net::parse("172.17.0.0/16").unwrap(),
            },
        ])
    }
}

/// Keys numbered 1, 2, 3...
#[derive(Default)]
pub struct Keys(AtomicU8);

impl KeyMaker for Keys {
    fn pair(&self) -> Result<KeyPair, DomainError> {
        let n = self.0.fetch_add(1, Ordering::SeqCst) + 1;
        Ok(KeyPair {
            private: SecretKey::from_bytes([n; 32]),
            public: PublicKey::from_bytes([n.wrapping_add(128); 32]),
        })
    }
    fn preshared(&self) -> Result<SecretKey, DomainError> {
        Ok(SecretKey::from_bytes([0; 32]))
    }
}

/// Port 51821 is a TCP listener (wg-easy's web page).
struct Ports;

#[async_trait]
impl HostPorts for Ports {
    async fn taken(&self) -> Result<BTreeSet<u16>, DomainError> {
        Ok(BTreeSet::from([22, 80, 51821]))
    }
}

/// Docker with the wg-easy app the previous installation left behind, on 51820/udp.
struct Docker;

#[async_trait]
impl ContainerEngine for Docker {
    async fn list_containers(&self) -> Result<Vec<AppContainer>, DomainError> {
        let port = |p: u16, proto: &str| PublishedPort {
            host_port: p,
            container_port: p,
            protocol: proto.into(),
        };
        Ok(vec![AppContainer {
            id: "abc".into(),
            name: "lar-wireguard".into(),
            project: Some("lar-wireguard".into()),
            service: Some("wg-easy".into()),
            image: "ghcr.io/wg-easy/wg-easy:14".into(),
            state: ContainerState::Running,
            status: "Up".into(),
            ports: vec![port(51820, "udp"), port(51821, "tcp")],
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

pub struct World {
    pub store: Arc<Store>,
    pub host: Arc<Host>,
    keys: Arc<Keys>,
}

impl World {
    /// Tools installed, nothing set up yet.
    pub fn empty() -> Self {
        Self {
            store: Arc::default(),
            host: Arc::new(Host {
                tools: AtomicBool::new(true),
                link: Mutex::default(),
                log: Mutex::default(),
                quick: Mutex::default(),
                sync: Mutex::default(),
            }),
            keys: Arc::default(),
        }
    }

    /// A server on 51822 with network 10.14.0.0/24, up; the log starts empty.
    pub async fn running() -> Self {
        let world = Self::empty();
        let input = ServerInput {
            enabled: true,
            endpoint: "casa.example.com".into(),
            port: 51822,
            subnet: "10.14.0.0/24".into(),
            route_all: false,
            dns: String::new(),
        };
        ConfigureServer::new(world.wg()).execute(input).await.unwrap();
        world.host.log.lock().unwrap().clear();
        world
    }

    pub fn wg(&self) -> Wireguard {
        Wireguard::new(
            self.store.clone(),
            self.host.clone(),
            self.keys.clone(),
            Arc::new(Ports),
            Arc::new(Docker),
        )
    }
}
