//! In-memory ports shared by the network use-case tests.
#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::{Clock, SessionToken, TokenSource};
use lar_domain::network::{
    ChangeGuard, Checkpoint, InterfaceKind, InterfaceName, LinkState, NetworkControl, NetworkInterface,
    NetworkSnapshot, PrimaryLink, PrimaryLinkStore, Ssid, WifiBand, WifiNetwork, WifiPassword, WifiSecurity,
};
use tokio::sync::Notify;

use super::ChangeCoordinator;

#[derive(Debug, Default)]
pub struct FakeClock(Mutex<Duration>);

impl FakeClock {
    pub fn advance(&self, by: Duration) {
        *self.0.lock().unwrap() += by;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000) + *self.0.lock().unwrap()
    }
}

#[derive(Debug, Default)]
pub struct CountingTokens(Mutex<u8>);

impl TokenSource for CountingTokens {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        let mut n = self.0.lock().unwrap();
        *n += 1;
        Ok(SessionToken::from_bytes([*n; 32]))
    }
}

/// Records what the use cases asked of the restore points.
#[derive(Debug, Default)]
pub struct FakeGuard {
    pub log: Mutex<Vec<String>>,
    /// The checkpoint is gone when confirmed (the manager already rolled back).
    pub vanished: Mutex<bool>,
}

impl FakeGuard {
    pub fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }
}

#[async_trait]
impl ChangeGuard for FakeGuard {
    async fn create(
        &self,
        devices: &[InterfaceName],
        rollback_after: Duration,
    ) -> Result<Checkpoint, DomainError> {
        let mut log = self.log.lock().unwrap();
        let names: Vec<_> = devices.iter().map(InterfaceName::as_str).collect();
        log.push(format!("create {} {}", names.join(","), rollback_after.as_secs()));
        Ok(Checkpoint(format!("/cp/{}", log.len())))
    }
    async fn confirm(&self, checkpoint: &Checkpoint) -> Result<(), DomainError> {
        self.log.lock().unwrap().push(format!("confirm {}", checkpoint.0));
        if *self.vanished.lock().unwrap() {
            return Err(DomainError::NotFound("checkpoint".into()));
        }
        Ok(())
    }
    async fn rollback(&self, checkpoint: &Checkpoint) -> Result<(), DomainError> {
        self.log
            .lock()
            .unwrap()
            .push(format!("rollback {}", checkpoint.0));
        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct MemoryStore(pub Mutex<Option<PrimaryLink>>);

#[async_trait]
impl PrimaryLinkStore for MemoryStore {
    async fn load(&self) -> Result<PrimaryLink, DomainError> {
        Ok(self.0.lock().unwrap().clone().unwrap_or(PrimaryLink::Automatic))
    }
    async fn save(&self, link: &PrimaryLink) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = Some(link.clone());
        Ok(())
    }
}

pub fn iface(name: &str, kind: InterfaceKind, gateway: bool) -> NetworkInterface {
    NetworkInterface {
        name: InterfaceName::parse(name).unwrap(),
        kind,
        state: LinkState::Connected,
        mac: None,
        ipv4: vec![],
        ipv6: vec![],
        gateway: gateway.then(|| "192.168.8.1".to_owned()),
        connection: None,
        is_primary: false,
    }
}

pub fn ap(ssid: &str, signal: u8, security: WifiSecurity, known: bool, in_use: bool) -> WifiNetwork {
    WifiNetwork {
        ssid: Ssid::parse(ssid).unwrap(),
        signal_percent: signal,
        security,
        frequency_mhz: 2437,
        band: WifiBand::Ghz2_4,
        known,
        in_use,
    }
}

/// A machine like Lucas's Pi: cable and Wi-Fi, both with a gateway.
#[derive(Debug)]
pub struct FakeNetwork {
    pub snapshot: Mutex<NetworkSnapshot>,
    pub networks: Mutex<Vec<WifiNetwork>>,
    pub calls: Mutex<Vec<String>>,
    /// When set, changes wait for a `notify_one` before finishing.
    pub hold: Option<Arc<Notify>>,
    pub fail: Mutex<bool>,
}

impl Default for FakeNetwork {
    fn default() -> Self {
        Self {
            snapshot: Mutex::new(NetworkSnapshot {
                interfaces: vec![
                    iface("eth0", InterfaceKind::Ethernet, true),
                    iface("wlan0", InterfaceKind::Wifi, true),
                ],
                wifi_enabled: true,
            }),
            networks: Mutex::new(vec![
                ap("Casa", 70, WifiSecurity::WpaPersonal, true, true),
                ap("Vizinho", 40, WifiSecurity::WpaPersonal, false, false),
                ap("Cafe", 30, WifiSecurity::Open, false, false),
                ap("Firma", 30, WifiSecurity::Enterprise, false, false),
            ]),
            calls: Mutex::default(),
            hold: None,
            fail: Mutex::new(false),
        }
    }
}

impl FakeNetwork {
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    /// Only the Wi-Fi has a gateway: it is the server's only way out.
    pub fn wifi_only(self) -> Self {
        self.snapshot.lock().unwrap().interfaces[0].gateway = None;
        self
    }

    /// Gives the Wi-Fi interface an address (`192.168.8.20/24`).
    pub fn wifi_address(self, cidr: &str) -> Self {
        self.snapshot.lock().unwrap().interfaces[1].ipv4 = vec![cidr.to_owned()];
        self
    }

    async fn change(&self, what: String) -> Result<(), DomainError> {
        if let Some(hold) = &self.hold {
            hold.notified().await;
        }
        if *self.fail.lock().unwrap() {
            return Err(DomainError::external("network manager", "boom"));
        }
        self.calls.lock().unwrap().push(what);
        Ok(())
    }
}

#[async_trait]
impl NetworkControl for FakeNetwork {
    async fn snapshot(&self) -> Result<NetworkSnapshot, DomainError> {
        Ok(self.snapshot.lock().unwrap().clone())
    }
    async fn request_scan(&self) -> Result<(), DomainError> {
        self.calls.lock().unwrap().push("scan".into());
        Ok(())
    }
    async fn wifi_networks(&self) -> Result<Vec<WifiNetwork>, DomainError> {
        Ok(self.networks.lock().unwrap().clone())
    }
    async fn connect_wifi(
        &self,
        ssid: &Ssid,
        password: Option<&WifiPassword>,
        hidden: bool,
    ) -> Result<(), DomainError> {
        let pw = password.map(WifiPassword::expose).unwrap_or("-");
        self.change(format!("connect {} {pw} {hidden}", ssid.to_display()))
            .await
    }
    async fn disconnect_wifi(&self) -> Result<(), DomainError> {
        self.change("disconnect".into()).await
    }
    async fn forget_wifi(&self, ssid: &Ssid) -> Result<(), DomainError> {
        self.change(format!("forget {}", ssid.to_display())).await
    }
    async fn set_wifi_enabled(&self, enabled: bool) -> Result<(), DomainError> {
        self.change(format!("wifi {enabled}")).await
    }
    async fn apply_primary(&self, link: &PrimaryLink) -> Result<(), DomainError> {
        let what = match link {
            PrimaryLink::Automatic => "auto".to_owned(),
            PrimaryLink::Interface(name) => name.to_string(),
        };
        self.change(format!("primary {what}")).await
    }
}

#[derive(Debug)]
pub struct Fakes {
    pub net: Arc<FakeNetwork>,
    pub guard: Arc<FakeGuard>,
    pub store: Arc<MemoryStore>,
    pub clock: Arc<FakeClock>,
    pub changes: ChangeCoordinator,
}

impl Fakes {
    pub fn with(net: FakeNetwork) -> Self {
        let guard = Arc::new(FakeGuard::default());
        let store = Arc::new(MemoryStore::default());
        let clock = Arc::new(FakeClock::default());
        let changes = ChangeCoordinator::new(
            guard.clone(),
            store.clone(),
            clock.clone(),
            Arc::new(CountingTokens::default()),
        );
        Self {
            net: Arc::new(net),
            guard,
            store,
            clock,
            changes,
        }
    }
}

impl Default for Fakes {
    fn default() -> Self {
        Self::with(FakeNetwork::default())
    }
}

/// The code of a broken rule; panics on any other error.
pub fn rule_code(e: DomainError) -> &'static str {
    match e {
        DomainError::Rule { code, .. } => code,
        other => panic!("expected a rule, got {other:?}"),
    }
}
