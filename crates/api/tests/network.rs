#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::network::{self, NetworkState};
use lar_api::protect;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::network::{
    ChangeCoordinator, ConfirmChange, ConnectWifi, DisconnectWifi, ForgetWifi, GetNetworkStatus,
    ListWifiNetworks, ScanWifi, SetPrimaryLink, SetWifiEnabled,
};
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::network::{
    ChangeGuard, Checkpoint, InterfaceKind, InterfaceName, LinkState, NetworkControl, NetworkInterface,
    NetworkSnapshot, PrimaryLink, PrimaryLinkStore, Ssid, WifiBand, WifiNetwork, WifiPassword, WifiSecurity,
};
use tower::ServiceExt;

// ---- fake ports -------------------------------------------------------------

struct FixedClock;
impl Clock for FixedClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000)
    }
}

#[derive(Default)]
struct Tokens(Mutex<u8>);
impl TokenSource for Tokens {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        let mut n = self.0.lock().unwrap();
        *n += 1;
        Ok(SessionToken::from_bytes([*n; 32]))
    }
}

fn iface(name: &str, kind: InterfaceKind, primary: bool) -> NetworkInterface {
    NetworkInterface {
        name: InterfaceName::parse(name).unwrap(),
        kind,
        state: LinkState::Connected,
        mac: Some("d8:3a:dd:00:00:01".into()),
        ipv4: vec!["192.168.8.181/24".into()],
        ipv6: vec![],
        gateway: Some("192.168.8.1".into()),
        connection: Some(format!("netplan-{name}")),
        is_primary: primary,
    }
}

/// Records every change; the Pi's layout: cable and Wi-Fi on the same network.
#[derive(Default)]
struct FakeNetwork {
    calls: Mutex<Vec<String>>,
}

#[async_trait]
impl NetworkControl for FakeNetwork {
    async fn snapshot(&self) -> Result<NetworkSnapshot, DomainError> {
        Ok(NetworkSnapshot {
            interfaces: vec![
                iface("eth0", InterfaceKind::Ethernet, true),
                NetworkInterface {
                    ipv4: vec!["192.168.8.182/24".into()],
                    ..iface("wlan0", InterfaceKind::Wifi, false)
                },
            ],
            wifi_enabled: true,
        })
    }
    async fn request_scan(&self) -> Result<(), DomainError> {
        Ok(())
    }
    async fn wifi_networks(&self) -> Result<Vec<WifiNetwork>, DomainError> {
        let network = |ssid: &str, in_use: bool| WifiNetwork {
            ssid: Ssid::parse(ssid).unwrap(),
            signal_percent: 70,
            security: WifiSecurity::WpaPersonal,
            frequency_mhz: 5180,
            band: WifiBand::Ghz5,
            known: in_use,
            in_use,
        };
        Ok(vec![network("Casa", false), network("Escritorio", true)])
    }
    async fn connect_wifi(&self, ssid: &Ssid, _: Option<&WifiPassword>, _: bool) -> Result<(), DomainError> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("connect {}", ssid.to_display()));
        Ok(())
    }
    async fn disconnect_wifi(&self) -> Result<(), DomainError> {
        self.calls.lock().unwrap().push("disconnect".into());
        Ok(())
    }
    async fn forget_wifi(&self, ssid: &Ssid) -> Result<(), DomainError> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("forget {}", ssid.to_display()));
        Ok(())
    }
    async fn set_wifi_enabled(&self, enabled: bool) -> Result<(), DomainError> {
        self.calls.lock().unwrap().push(format!("wifi {enabled}"));
        Ok(())
    }
    async fn apply_primary(&self, _: &PrimaryLink) -> Result<(), DomainError> {
        self.calls.lock().unwrap().push("primary".into());
        Ok(())
    }
}

struct FakeGuard;
#[async_trait]
impl ChangeGuard for FakeGuard {
    async fn create(&self, _: &[InterfaceName], _: Duration) -> Result<Checkpoint, DomainError> {
        Ok(Checkpoint("/cp/1".into()))
    }
    async fn confirm(&self, _: &Checkpoint) -> Result<(), DomainError> {
        Ok(())
    }
    async fn rollback(&self, _: &Checkpoint) -> Result<(), DomainError> {
        Ok(())
    }
}

#[derive(Default)]
struct MemoryStore(Mutex<Option<PrimaryLink>>);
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

/// Auth ports with no users and no sessions: every protected request is anonymous.
struct Nobody;
#[async_trait]
impl UserRepository for Nobody {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(true)
    }
    async fn create_first(&self, _: &Username, _: &str) -> Result<User, DomainError> {
        Err(DomainError::Conflict("exists".into()))
    }
    async fn find_credentials(&self, _: &Username) -> Result<Option<Credentials>, DomainError> {
        Ok(None)
    }
}
#[async_trait]
impl SessionStore for Nobody {
    async fn create(
        &self,
        _: &SessionToken,
        _: i64,
        _: SystemTime,
        _: SystemTime,
    ) -> Result<(), DomainError> {
        Ok(())
    }
    async fn find_user(&self, _: &SessionToken, _: SystemTime) -> Result<Option<User>, DomainError> {
        Ok(None)
    }
    async fn delete(&self, _: &SessionToken) -> Result<(), DomainError> {
        Ok(())
    }
}
#[async_trait]
impl PasswordHasher for Nobody {
    async fn hash(&self, _: &Password) -> Result<String, DomainError> {
        Ok(String::new())
    }
    async fn verify(&self, _: &str, _: Option<&str>) -> Result<bool, DomainError> {
        Ok(false)
    }
}

// ---- app --------------------------------------------------------------------

struct Fixture {
    net: Arc<FakeNetwork>,
    store: Arc<MemoryStore>,
    state: NetworkState,
}

fn fixture() -> Fixture {
    let net = Arc::new(FakeNetwork::default());
    let store = Arc::new(MemoryStore::default());
    let changes = ChangeCoordinator::new(
        Arc::new(FakeGuard),
        store.clone(),
        Arc::new(FixedClock),
        Arc::new(Tokens::default()),
    );
    let state = NetworkState {
        status: GetNetworkStatus::new(net.clone(), changes.clone()),
        scan: ScanWifi::new(net.clone()),
        list_networks: ListWifiNetworks::new(net.clone()),
        connect: ConnectWifi::new(net.clone(), changes.clone()),
        disconnect: DisconnectWifi::new(net.clone(), changes.clone()),
        forget: ForgetWifi::new(net.clone(), changes.clone()),
        set_wifi_enabled: SetWifiEnabled::new(net.clone(), changes.clone()),
        set_primary: SetPrimaryLink::new(net.clone(), changes.clone()),
        confirm: ConfirmChange::new(changes),
    };
    Fixture { net, store, state }
}

fn app(f: &Fixture) -> axum::Router {
    axum::Router::new().nest("/api/v1/network", network::routes(f.state.clone()))
}

struct Reply {
    status: StatusCode,
    json: serde_json::Value,
}

async fn send(app: axum::Router, method: &str, uri: &str, body: Option<serde_json::Value>) -> Reply {
    let req = Request::builder().method(method).uri(uri);
    let req = match body {
        Some(json) => req
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json.to_string())),
        None => req.body(Body::empty()),
    }
    .unwrap();
    let res = app.oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    Reply {
        status,
        json: serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    }
}

// ---- tests ------------------------------------------------------------------

#[tokio::test]
async fn status_in_camel_case() {
    let f = fixture();
    let r = send(app(&f), "GET", "/api/v1/network/status", None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["wifiEnabled"], true);
    assert_eq!(r.json["primary"], serde_json::Value::Null);
    assert_eq!(r.json["pending"], serde_json::Value::Null);
    let eth = &r.json["interfaces"][0];
    assert_eq!(eth["name"], "eth0");
    assert_eq!(eth["kind"], "ethernet");
    assert_eq!(eth["state"], "connected");
    assert_eq!(eth["isPrimary"], true);
    assert_eq!(eth["ipv4"][0], "192.168.8.181/24");
    assert_eq!(r.json["interfaces"][1]["kind"], "wifi");
}

#[tokio::test]
async fn wifi_networks_and_scan() {
    let f = fixture();
    let r = send(app(&f), "GET", "/api/v1/network/wifi/networks", None).await;
    assert_eq!(r.status, StatusCode::OK);
    let casa = r
        .json
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["ssid"] == "Casa")
        .unwrap();
    assert_eq!(casa["signalPercent"], 70);
    assert_eq!(casa["security"], "wpaPersonal");
    assert_eq!(casa["band"], "5GHz");
    assert_eq!(casa["inUse"], false);
    let r = send(app(&f), "POST", "/api/v1/network/wifi/scan", None).await;
    assert_eq!(r.status, StatusCode::ACCEPTED);
}

#[tokio::test]
async fn connect_then_confirm() {
    let f = fixture();
    let body = serde_json::json!({ "ssid": "Casa", "password": "long-enough" });
    let r = send(app(&f), "POST", "/api/v1/network/wifi/connect", Some(body)).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["expiresInSeconds"], 60);
    let token = r.json["token"].as_str().unwrap().to_owned();
    assert_eq!(token.len(), 64);
    assert!(!r.json.to_string().contains("long-enough"));
    assert_eq!(*f.net.calls.lock().unwrap(), ["connect Casa"]);

    let status = send(app(&f), "GET", "/api/v1/network/status", None).await;
    assert_eq!(status.json["pending"]["kind"], "connectWifi");
    assert_eq!(status.json["pending"]["expiresInSeconds"], 60);

    let r = send(
        app(&f),
        "POST",
        "/api/v1/network/confirm",
        Some(serde_json::json!({ "token": token })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    // A retry (its first answer lost on the way back) is told the change was kept.
    let r = send(
        app(&f),
        "POST",
        "/api/v1/network/confirm",
        Some(serde_json::json!({ "token": token })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    // Any other token finds nothing.
    let r = send(
        app(&f),
        "POST",
        "/api/v1/network/confirm",
        Some(serde_json::json!({ "token": "ab".repeat(32) })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn bad_password_length_is_400() {
    let f = fixture();
    for password in ["short", &"x".repeat(64)] {
        let body = serde_json::json!({ "ssid": "Casa", "password": password });
        let r = send(app(&f), "POST", "/api/v1/network/wifi/connect", Some(body)).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST);
        assert_eq!(r.json["code"], "invalid");
        assert!(!r.json.to_string().contains(password));
    }
    let r = send(
        app(&f),
        "PUT",
        "/api/v1/network/primary",
        Some(serde_json::json!({ "interface": "../etc" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert!(f.net.calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn second_change_while_pending_is_409() {
    let f = fixture();
    let r = send(
        app(&f),
        "PUT",
        "/api/v1/network/primary",
        Some(serde_json::json!({ "interface": "wlan0" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let token = r.json["token"].as_str().unwrap().to_owned();
    // Not saved until confirmed.
    assert_eq!(f.store.load().await.unwrap(), PrimaryLink::Automatic);

    let r = send(app(&f), "POST", "/api/v1/network/wifi/disconnect", None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.json["code"], "conflict");
    let r = send(
        app(&f),
        "PUT",
        "/api/v1/network/wifi/enabled",
        Some(serde_json::json!({ "enabled": false })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);

    let r = send(
        app(&f),
        "POST",
        "/api/v1/network/confirm",
        Some(serde_json::json!({ "token": token })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(
        f.store.load().await.unwrap(),
        PrimaryLink::Interface(InterfaceName::parse("wlan0").unwrap())
    );
    let r = send(app(&f), "DELETE", "/api/v1/network/wifi/networks/Casa", None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(f.net.calls.lock().unwrap().last().unwrap(), "forget Casa");
}

#[tokio::test]
async fn forgetting_an_inactive_network_is_immediate() {
    let f = fixture();
    let r = send(app(&f), "DELETE", "/api/v1/network/wifi/networks/Casa", None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["pending"], serde_json::Value::Null);
    // Nothing waits for confirmation: the next change starts at once.
    let r = send(app(&f), "DELETE", "/api/v1/network/wifi/networks/Casa", None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(*f.net.calls.lock().unwrap(), ["forget Casa", "forget Casa"]);
}

#[tokio::test]
async fn forgetting_the_network_in_use_waits_for_confirmation() {
    let f = fixture();
    let r = send(
        app(&f),
        "DELETE",
        "/api/v1/network/wifi/networks/Escritorio",
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(r.json["pending"]["token"].is_string());
    assert_eq!(r.json["pending"]["expiresInSeconds"], 60);
    let r = send(app(&f), "DELETE", "/api/v1/network/wifi/networks/Casa", None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
}

/// `PUT /wifi/enabled` as if it arrived on a connection to `server` from `client`.
async fn wifi_off_from(f: &Fixture, server: &str, client: &str) -> Reply {
    let mut req = Request::builder()
        .method("PUT")
        .uri("/api/v1/network/wifi/enabled")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"enabled":false}"#))
        .unwrap();
    req.extensions_mut()
        .insert(network::ServerAddr(server.parse().unwrap()));
    req.extensions_mut()
        .insert(axum::extract::ConnectInfo::<std::net::SocketAddr>(
            client.parse().unwrap(),
        ));
    let res = app(f).oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    Reply {
        status,
        json: serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    }
}

#[tokio::test]
async fn refuses_wifi_off_under_a_request_that_came_over_wifi() {
    let f = fixture();
    let r = wifi_off_from(&f, "192.168.8.182:443", "192.168.8.50:51000").await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.json["code"], "network_wifi_carries_request");
    assert!(f.net.calls.lock().unwrap().is_empty());
    // The same request over the cable's address goes through.
    let r = wifi_off_from(&f, "192.168.8.181:443", "192.168.8.50:51000").await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(*f.net.calls.lock().unwrap(), ["wifi false"]);
}

#[tokio::test]
async fn every_route_needs_a_session() {
    let f = fixture();
    let nobody = Arc::new(Nobody);
    let clock = Arc::new(FixedClock);
    let tokens = Arc::new(Tokens::default());
    let authenticate = Authenticate::new(nobody.clone(), clock.clone());
    let auth = AuthState {
        status: GetAuthStatus::new(nobody.clone(), authenticate.clone()),
        setup: SetupAdmin::new(
            nobody.clone(),
            nobody.clone(),
            nobody.clone(),
            clock.clone(),
            tokens.clone(),
        ),
        login: Login::new(nobody.clone(), nobody.clone(), nobody.clone(), clock, tokens),
        logout: Logout::new(nobody),
        authenticate,
    };
    let app = protect(app(&f), auth);
    for (method, uri) in [
        ("GET", "/api/v1/network/status"),
        ("POST", "/api/v1/network/wifi/scan"),
        ("GET", "/api/v1/network/wifi/networks"),
        ("POST", "/api/v1/network/wifi/connect"),
        ("POST", "/api/v1/network/wifi/disconnect"),
        ("DELETE", "/api/v1/network/wifi/networks/Casa"),
        ("PUT", "/api/v1/network/wifi/enabled"),
        ("PUT", "/api/v1/network/primary"),
        ("POST", "/api/v1/network/confirm"),
    ] {
        let r = send(app.clone(), method, uri, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        assert_eq!(r.json["code"], "unauthorized");
    }
    assert!(f.net.calls.lock().unwrap().is_empty());
}
