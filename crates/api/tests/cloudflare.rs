#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::cloudflare::{self, CloudflareState};
use lar_api::protect;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::cloudflare::{
    ConnectTunnel, GetTunnel, ListPublications, Publish, RemoveTunnel, SetTunnel, TunnelLock, Unpublish,
};
use lar_application::gateway::ProxyTrust;
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{
    ConnectorState, DnsRecord, NewPublication, Publication, PublicationStore, TunnelApi, TunnelConnector,
    TunnelStore, TunnelToken, Zone,
};
use lar_domain::gateway::{Hostname, NewRoute, Route, RouteChange, RouteId, RouteRepository};
use serde_json::{Value, json};
use tower::ServiceExt;

#[path = "support/cloudflare_connect.rs"]
mod connect;
#[path = "support/cloudflare_oauth.rs"]
mod oauth;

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

/// Zone `example.com`, no existing records; logs ingress and DNS calls.
#[derive(Default)]
struct Api(Mutex<Vec<String>>, Mutex<Option<Arc<connect::Pause>>>);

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
    async fn add_ingress(&self, _: &ApiToken, _: &TunnelToken, h: &str, s: &str) -> Result<(), DomainError> {
        self.log(format!("ingress+ {h} {s}"));
        Ok(())
    }
    async fn remove_ingress(&self, _: &ApiToken, _: &TunnelToken, h: &str) -> Result<(), DomainError> {
        self.log(format!("ingress- {h}"));
        Ok(())
    }
    async fn find_record(&self, _: &ApiToken, _: &str, _: &str) -> Result<Option<DnsRecord>, DomainError> {
        Ok(None)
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

struct World {
    app: axum::Router,
    connector: Arc<Connector>,
    trust: ProxyTrust,
    api: Arc<Api>,
    oauth: Arc<oauth::Provider>,
}

fn world() -> World {
    world_with_oauth(false)
}

fn world_with_oauth(enabled: bool) -> World {
    let store = Arc::new(Store::default());
    let connector = Arc::new(Connector::default());
    let trust = ProxyTrust::default();
    let lock = TunnelLock::default();
    let api = Arc::new(Api::default());
    let (tokens, provider, pending, clock) = oauth::credentials(enabled);
    let publications = Arc::new(Publications::default());
    let routes = Arc::new(NoRoutes);
    let set_tunnel = SetTunnel::new(store.clone(), connector.clone(), trust.clone(), lock.clone());
    let connect_tunnel = ConnectTunnel::new(
        tokens.clone(),
        store.clone(),
        api.clone(),
        Arc::new(connect::Addresses),
        set_tunnel.clone(),
        3000,
    );
    let state = CloudflareState {
        get_tunnel: GetTunnel::new(store.clone(), connector.clone(), tokens.clone(), api.clone()),
        oauth: oauth::state(
            tokens.as_ref().clone(),
            provider.clone(),
            pending,
            clock,
            connect_tunnel.clone(),
        ),
        connect_tunnel,
        set_tunnel,
        remove_tunnel: RemoveTunnel::new(
            store.clone(),
            connector.clone(),
            trust.clone(),
            lock,
            tokens.clone(),
            api.clone(),
        ),
        list_publications: ListPublications::new(publications.clone()),
        publish: Publish::new(
            api.clone(),
            tokens.clone(),
            store.clone(),
            publications.clone(),
            routes.clone(),
            "http://127.0.0.1:3000".into(),
        ),
        unpublish: Unpublish::new(api.clone(), tokens, store, publications, routes),
    };
    let app = axum::Router::new().nest("/api/v1/cloudflare", cloudflare::routes(state));
    World {
        app,
        connector,
        trust,
        api,
        oauth: provider,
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
            "apiTokenConfigured": true, "credential": "apiKey", "reconnectNeeded": false, "oauthAvailable": false, "connections": null, "createdByLaros": false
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
            "apiTokenConfigured": true, "credential": "apiKey", "reconnectNeeded": false, "oauthAvailable": false, "connections": 4, "createdByLaros": false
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
    for (method, path) in [
        ("POST", "/api/v1/cloudflare/oauth/start"),
        ("POST", "/api/v1/cloudflare/oauth/finish"),
        ("DELETE", "/api/v1/cloudflare/oauth"),
    ] {
        assert_eq!(
            call(&app, method, path, Some(json!({}))).await.0,
            StatusCode::UNAUTHORIZED
        );
    }
    assert!(connector.0.lock().unwrap().is_none());
    assert!(api.0.lock().unwrap().is_empty());
}
