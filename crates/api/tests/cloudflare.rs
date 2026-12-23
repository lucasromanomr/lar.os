#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::cloudflare::{self, AppAddressesState, CloudflareState};
use lar_api::protect;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::cloudflare::{
    AppAddressTunnel, ConnectTunnel, DisableAppAddresses, EnableAppAddresses, GetAppAddressSetup,
    GetAppAddresses, GetTunnel, ListPublications, PreviewAppAddresses, Publish, RemoveTunnel, SetTunnel,
    TunnelLock, Unpublish,
};
use lar_application::gateway::ProxyTrust;
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::certificates::{AcmeSettings, AcmeSettingsStore, ApiToken, NetworkIdentity};
use lar_domain::cloudflare::{
    AppAddressSettings, AppAddressStore, CloudflareCredential, ConnectorState, DnsRecord, IngressRule,
    IngressSnapshot, NewIngress, NewPublication, Publication, PublicationStore, TunnelApi, TunnelConnector,
    TunnelStore, TunnelToken, Zone,
};
use lar_domain::gateway::{Hostname, NewRoute, Route, RouteChange, RouteId, RouteRepository};
use serde_json::{Value, json};
use tower::ServiceExt;

#[path = "support/cloudflare_connect.rs"]
mod connect;

const ID: &str = "6ff42ae2-765d-4adf-8112-31c55c1551ef";
const TOKEN: &str =
    "eyJhIjoiYWNjIiwidCI6IjZmZjQyYWUyLTc2NWQtNGFkZi04MTEyLTMxYzU1YzE1NTFlZiIsInMiOiJjMlZqIn0=";

#[derive(Default)]
struct Store(Mutex<Option<TunnelToken>>, Mutex<Option<String>>);

#[async_trait]
impl TunnelStore for Store {
    async fn load(&self) -> Result<Option<TunnelToken>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn save(&self, t: &TunnelToken) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = Some(t.clone());
        if self.1.lock().unwrap().as_deref() != Some(t.tunnel_id()) {
            *self.1.lock().unwrap() = None;
        }
        Ok(())
    }
    async fn save_created(&self, t: &TunnelToken) -> Result<(), DomainError> {
        self.save(t).await?;
        *self.1.lock().unwrap() = Some(t.tunnel_id().to_owned());
        Ok(())
    }
    async fn created_by_laros(&self) -> Result<bool, DomainError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|token| self.1.lock().unwrap().as_deref() == Some(token.tunnel_id())))
    }
    async fn clear(&self) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = None;
        *self.1.lock().unwrap() = None;
        Ok(())
    }
}

#[derive(Default)]
struct AddressSettings(Mutex<Option<AppAddressSettings>>);

#[async_trait]
impl AppAddressStore for AddressSettings {
    async fn load(&self) -> Result<Option<AppAddressSettings>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }

    async fn save(&self, settings: &AppAddressSettings) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = Some(settings.clone());
        Ok(())
    }

    async fn clear(&self) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

#[derive(Default)]
struct Connector(Mutex<Option<String>>);

#[async_trait]
impl TunnelConnector for Connector {
    async fn state(&self) -> Result<ConnectorState, DomainError> {
        Ok(if self.0.lock().unwrap().is_some() {
            ConnectorState::Running
        } else {
            ConnectorState::Absent
        })
    }
    async fn start(&self, t: &TunnelToken) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = Some(t.expose().to_owned());
        Ok(())
    }
    async fn stop(&self) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

/// A saved API token and nothing else (the ACME half is unused here).
struct Tokens;

#[async_trait]
impl AcmeSettingsStore for Tokens {
    async fn load(&self) -> Result<Option<AcmeSettings>, DomainError> {
        Ok(None)
    }
    async fn save(&self, _: &AcmeSettings) -> Result<(), DomainError> {
        Ok(())
    }
    async fn load_cloudflare_token(&self) -> Result<Option<ApiToken>, DomainError> {
        Ok(Some(ApiToken::parse("abcdefghijklmnopqrstuvwxyz").unwrap()))
    }
    async fn save_cloudflare_token(&self, _: &ApiToken) -> Result<(), DomainError> {
        Ok(())
    }
}

#[async_trait]
impl CloudflareCredential for Tokens {
    async fn token(&self) -> Result<Option<ApiToken>, DomainError> {
        self.load_cloudflare_token().await
    }
}

/// Zone `example.com`, no existing records; logs ingress and DNS calls.
#[derive(Default)]
struct Api(
    Mutex<Vec<String>>,
    Mutex<Vec<IngressRule>>,
    Mutex<Option<Arc<connect::Pause>>>,
);

impl Api {
    fn log(&self, line: String) {
        self.0.lock().unwrap().push(line);
    }
}

#[async_trait]
impl TunnelApi for Api {
    async fn zones(&self, _: &ApiToken) -> Result<Vec<Zone>, DomainError> {
        Ok(vec![Zone {
            id: "z1".into(),
            name: "example.com".into(),
        }])
    }
    async fn check_tunnel(&self, _: &ApiToken, _: &TunnelToken) -> Result<(), DomainError> {
        Ok(())
    }
    async fn connections(&self, _: &ApiToken, _: &TunnelToken) -> Result<u32, DomainError> {
        Ok(4)
    }
    async fn connected_clients(&self, _: &ApiToken, _: &TunnelToken) -> Result<usize, DomainError> {
        Ok(1)
    }
    async fn add_ingress(&self, _: &ApiToken, _: &TunnelToken, h: &str, s: &str) -> Result<(), DomainError> {
        self.log(format!("ingress+ {h} {s}"));
        Ok(())
    }
    async fn remove_ingress(&self, _: &ApiToken, _: &TunnelToken, h: &str) -> Result<(), DomainError> {
        self.log(format!("ingress- {h}"));
        Ok(())
    }
    async fn ingress(&self, _: &ApiToken, _: &TunnelToken) -> Result<Vec<IngressRule>, DomainError> {
        Ok(self.1.lock().unwrap().clone())
    }
    async fn plan_app_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        name: Option<&Hostname>,
        _: &str,
        service: &str,
    ) -> Result<Option<NewIngress>, DomainError> {
        Ok(name.map(|name| NewIngress {
            before: None,
            after: format!("{name} {service}"),
        }))
    }
    async fn create_app_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        edit: &NewIngress,
    ) -> Result<(), DomainError> {
        self.log(format!("ingress+ {}", edit.after));
        Ok(())
    }
    async fn undo_app_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        edit: &NewIngress,
    ) -> Result<(), DomainError> {
        self.log(format!("undo ingress+ {}", edit.after));
        Ok(())
    }
    async fn adopt_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        host: &Hostname,
        _: &IngressSnapshot,
        service: &str,
    ) -> Result<(), DomainError> {
        let mut ingress = self.1.lock().unwrap();
        let rule = ingress
            .iter_mut()
            .find(|r| r.hostname.as_deref() == Some(host.as_str()))
            .unwrap();
        rule.service = service.to_owned();
        Ok(())
    }
    async fn restore_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        _: &IngressSnapshot,
        _: &str,
    ) -> Result<(), DomainError> {
        Err(DomainError::Unavailable("app addresses"))
    }
    async fn ensure_wildcard_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        host: &str,
        _: &str,
    ) -> Result<bool, DomainError> {
        self.log(format!("wildcard+ {host}"));
        Ok(true)
    }
    async fn remove_wildcard_ingress(
        &self,
        _: &ApiToken,
        _: &TunnelToken,
        host: &str,
        _: &str,
    ) -> Result<bool, DomainError> {
        self.log(format!("wildcard- {host}"));
        Ok(true)
    }
    async fn find_record(&self, _: &ApiToken, _: &str, host: &str) -> Result<Option<DnsRecord>, DomainError> {
        Ok(self
            .1
            .lock()
            .unwrap()
            .iter()
            .any(|r| r.hostname.as_deref() == Some(host))
            .then(|| DnsRecord {
                id: "manual".into(),
                kind: "CNAME".into(),
                content: format!("{ID}.cfargotunnel.com"),
                proxied: true,
            }))
    }
    async fn records_at(
        &self,
        token: &ApiToken,
        zone: &str,
        host: &str,
    ) -> Result<Vec<DnsRecord>, DomainError> {
        Ok(self.find_record(token, zone, host).await?.into_iter().collect())
    }
    async fn create_cname(
        &self,
        _: &ApiToken,
        _: &str,
        name: &str,
        target: &str,
    ) -> Result<String, DomainError> {
        self.log(format!("cname+ {name} {target}"));
        Ok("r1".into())
    }
    async fn delete_record(&self, _: &ApiToken, _: &str, id: &str) -> Result<(), DomainError> {
        self.log(format!("cname- {id}"));
        Ok(())
    }
}

#[derive(Default)]
struct Publications(Mutex<Vec<Publication>>);

#[async_trait]
impl PublicationStore for Publications {
    async fn list(&self) -> Result<Vec<Publication>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn insert(&self, n: NewPublication) -> Result<Publication, DomainError> {
        let mut all = self.0.lock().unwrap();
        let p = Publication {
            id: all.len() as i64 + 1,
            hostname: n.hostname,
            zone_id: n.zone_id,
            dns_record_id: n.dns_record_id,
            route_id: n.route_id,
            created_route: n.created_route,
        };
        all.push(p.clone());
        Ok(p)
    }
    async fn delete(&self, id: i64) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let before = all.len();
        all.retain(|p| p.id != id);
        if all.len() == before {
            return Err(DomainError::NotFound("publication".into()));
        }
        Ok(())
    }
}

/// No gateway routes: these tests publish Lar itself.
struct NoRoutes;

#[async_trait]
impl RouteRepository for NoRoutes {
    async fn list(&self) -> Result<Vec<Route>, DomainError> {
        Ok(Vec::new())
    }
    async fn find_enabled(&self, _: &Hostname) -> Result<Option<Route>, DomainError> {
        Ok(None)
    }
    async fn insert(&self, _: NewRoute) -> Result<Route, DomainError> {
        Err(DomainError::Unavailable("routes"))
    }
    async fn update(&self, _: RouteId, _: RouteChange) -> Result<Route, DomainError> {
        Err(DomainError::NotFound("route".into()))
    }
    async fn delete(&self, _: RouteId) -> Result<(), DomainError> {
        Err(DomainError::NotFound("route".into()))
    }
}

struct Network;

impl NetworkIdentity for Network {
    fn hostname(&self) -> Result<String, DomainError> {
        Ok("lar".into())
    }
    fn addresses(&self) -> Result<Vec<std::net::IpAddr>, DomainError> {
        self.private_addresses()
    }
    fn private_addresses(&self) -> Result<Vec<std::net::IpAddr>, DomainError> {
        Ok(vec![[192, 168, 0, 2].into()])
    }
}

struct NoApps;

#[async_trait]
impl lar_domain::apps::AppRepository for NoApps {
    async fn list(&self) -> Result<Vec<lar_domain::apps::InstalledApp>, DomainError> {
        Ok(Vec::new())
    }
    async fn get(
        &self,
        _: &lar_domain::apps::AppId,
    ) -> Result<Option<lar_domain::apps::InstalledApp>, DomainError> {
        Ok(None)
    }
    async fn save(&self, _: &lar_domain::apps::InstalledApp) -> Result<(), DomainError> {
        unimplemented!()
    }
    async fn delete(&self, _: &lar_domain::apps::AppId) -> Result<bool, DomainError> {
        unimplemented!()
    }
}

struct World {
    app: axum::Router,
    connector: Arc<Connector>,
    trust: ProxyTrust,
    api: Arc<Api>,
}

fn world() -> World {
    world_with_trial(false)
}

fn world_with_trial(trial: bool) -> World {
    let store = Arc::new(Store::default());
    let connector = Arc::new(Connector::default());
    let trust = ProxyTrust::default();
    let lock = TunnelLock::default();
    let api = Arc::new(Api::default());
    let tokens = Arc::new(Tokens);
    let publications = Arc::new(Publications::default());
    let routes = Arc::new(NoRoutes);
    let settings = Arc::new(AddressSettings::default());
    let remote = AppAddressTunnel::new(
        api.clone(),
        tokens.clone(),
        store.clone(),
        Arc::new(Network),
        ([0, 0, 0, 0], 3000).into(),
    );
    let set_tunnel = SetTunnel::new(store.clone(), connector.clone(), trust.clone(), lock.clone());
    let state = CloudflareState {
        app_addresses: AppAddressesState {
            setup: GetAppAddressSetup::new(remote.clone(), publications.clone()),
            preview: PreviewAppAddresses::new(Arc::new(NoApps), routes.clone(), publications.clone(), 3000),
            read: GetAppAddresses::new(
                remote.clone(),
                settings.clone(),
                publications.clone(),
                routes.clone(),
                Arc::new(NoApps),
            ),
            enable: EnableAppAddresses::new(
                remote,
                connector.clone(),
                publications.clone(),
                settings.clone(),
                routes.clone(),
                lock.clone(),
            ),
            disable: DisableAppAddresses::new(
                api.clone(),
                tokens.clone(),
                store.clone(),
                settings.clone(),
                lock.clone(),
            ),
            trial,
        },
        get_tunnel: GetTunnel::new(store.clone(), connector.clone(), tokens.clone(), api.clone()),
        connect_tunnel: ConnectTunnel::new(
            tokens.clone(),
            tokens.clone(),
            store.clone(),
            api.clone(),
            Arc::new(connect::Addresses),
            set_tunnel.clone(),
            3000,
        ),
        set_tunnel,
        remove_tunnel: RemoveTunnel::new(
            store.clone(),
            connector.clone(),
            trust.clone(),
            lock.clone(),
            tokens.clone(),
            api.clone(),
            settings.clone(),
        ),
        list_publications: ListPublications::new(publications.clone()),
        publish: Publish::new(
            api.clone(),
            tokens.clone(),
            store.clone(),
            publications.clone(),
            routes.clone(),
            "http://127.0.0.1:3000".into(),
            lock.clone(),
        ),
        unpublish: Unpublish::new(api.clone(), tokens, store, publications, routes, settings, lock),
    };
    let app = axum::Router::new().nest("/api/v1/cloudflare", cloudflare::routes(state));
    World {
        app,
        connector,
        trust,
        api,
    }
}

async fn send(app: &axum::Router, method: &str, body: Option<Value>) -> (StatusCode, String) {
    call(app, method, "/api/v1/cloudflare/tunnel", body).await
}

async fn call(app: &axum::Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, String) {
    let req = Request::builder().method(method).uri(uri);
    let req = match body {
        Some(b) => req
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string())),
        None => req.body(Body::empty()),
    }
    .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

#[tokio::test]
async fn tunnel_lifecycle_never_returns_the_token() {
    let World {
        app,
        connector,
        trust,
        ..
    } = world();
    let (_, body) = send(&app, "GET", None).await;
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({
            "configured": false, "tunnelId": null, "connector": "absent",
            "apiTokenConfigured": true, "connections": null, "createdByLaros": false
        })
    );

    let (status, body) = send(&app, "PUT", Some(json!({ "token": "nonsense-secret-ish" }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(!body.contains("nonsense"), "input is not echoed: {body}");

    let pasted = format!("sudo cloudflared service install {TOKEN}");
    let (status, body) = send(&app, "PUT", Some(json!({ "token": pasted }))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({
            "configured": true, "tunnelId": ID, "connector": "running",
            "apiTokenConfigured": true, "connections": 4, "createdByLaros": false
        })
    );
    assert_eq!(connector.0.lock().unwrap().as_deref(), Some(TOKEN));
    assert!(trust.cloudflare());

    let (status, _) = send(&app, "DELETE", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(connector.0.lock().unwrap().is_none());
    assert!(!trust.cloudflare());
}

#[tokio::test]
async fn publish_and_unpublish_a_host_name() {
    let w = world();
    let path = "/api/v1/cloudflare/publications";
    let body = Some(json!({ "hostname": "lar.example.com" }));
    let (status, _) = call(&w.app, "POST", path, body.clone()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "no tunnel yet");

    send(&w.app, "PUT", Some(json!({ "token": TOKEN }))).await;
    let (status, created) = call(&w.app, "POST", path, body).await;
    assert_eq!(status, StatusCode::CREATED);
    let expected = json!({
        "id": 1, "hostname": "lar.example.com", "url": "https://lar.example.com",
        "routeId": null, "createdRoute": false, "createdDnsRecord": true
    });
    assert_eq!(serde_json::from_str::<Value>(&created).unwrap(), expected);
    let (_, listed) = call(&w.app, "GET", path, None).await;
    assert_eq!(serde_json::from_str::<Value>(&listed).unwrap(), json!([expected]));

    let (status, _) = call(&w.app, "POST", path, Some(json!({ "hostname": "not a host" }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = call(&w.app, "DELETE", &format!("{path}/1"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = call(&w.app, "DELETE", &format!("{path}/1"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        *w.api.0.lock().unwrap(),
        [
            format!("cname+ lar.example.com {ID}.cfargotunnel.com"),
            "ingress+ lar.example.com http://127.0.0.1:3000".to_owned(),
            "ingress- lar.example.com".to_owned(),
            "cname- r1".to_owned(),
        ]
    );
}

// ---- session ----------------------------------------------------------------

/// Auth ports with no users and no sessions: every protected request is anonymous.
struct NoOne;

#[async_trait]
impl UserRepository for NoOne {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(true)
    }
    async fn create_first(&self, _: &Username, _: &str) -> Result<User, DomainError> {
        Err(DomainError::Conflict("already set up".into()))
    }
    async fn find_credentials(&self, _: &Username) -> Result<Option<Credentials>, DomainError> {
        Ok(None)
    }
}

#[async_trait]
impl SessionStore for NoOne {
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
impl PasswordHasher for NoOne {
    async fn hash(&self, _: &Password) -> Result<String, DomainError> {
        Ok(String::new())
    }
    async fn verify(&self, _: &str, _: Option<&str>) -> Result<bool, DomainError> {
        Ok(false)
    }
}

impl Clock for NoOne {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }
}

impl TokenSource for NoOne {
    fn new_token(&self) -> Result<SessionToken, DomainError> {
        Ok(SessionToken::from_bytes([1; 32]))
    }
}

#[tokio::test]
async fn needs_a_session() {
    let no = Arc::new(NoOne);
    let authenticate = Authenticate::new(no.clone(), no.clone());
    let auth = AuthState {
        status: GetAuthStatus::new(no.clone(), authenticate.clone()),
        setup: SetupAdmin::new(no.clone(), no.clone(), no.clone(), no.clone(), no.clone()),
        login: Login::new(no.clone(), no.clone(), no.clone(), no.clone(), no.clone()),
        logout: Logout::new(no),
        authenticate,
    };
    let World {
        app, connector, api, ..
    } = world();
    let app = protect(app, auth);
    for method in ["GET", "PUT", "DELETE"] {
        let (status, _) = send(&app, method, Some(json!({ "token": TOKEN }))).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method}");
    }
    let body = Some(json!({ "hostname": "lar.example.com" }));
    let (status, _) = call(&app, "POST", "/api/v1/cloudflare/publications", body).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = call(&app, "POST", "/api/v1/cloudflare/connect", Some(json!({}))).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(connector.0.lock().unwrap().is_none());
    assert!(api.0.lock().unwrap().is_empty());
}

#[path = "support/api_token_state.rs"]
mod api_token_state;
#[path = "cloudflare/app_addresses.rs"]
mod app_addresses;
#[path = "support/approval_state.rs"]
mod approval_state;
