#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::auth::AuthState;
use lar_api::protect;
use lar_api::tailscale::{self, TailscaleState};
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::tailscale::{
    ConnectTailscale, CreateExposure, DeleteExposure, DisconnectTailscale, ExposureLock, ForgetTailscaleKey,
    GetTailscaleSettings, GetTailscaleStatus, InstallTailscale, ListExposures, LogoutTailscale,
    ResumeTailscale, StartTailscaleService,
};
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::certificates::Issued;
use lar_domain::gateway::{Hostname, NewRoute, Route, RouteChange, RouteId, RouteRepository, Upstream};
use lar_domain::ssh::{SshService, SshStatus};
use lar_domain::tailscale::{
    Exposure, ExposureListeners, ExposureMode, ExposurePort, ExposureStore, ServedPort, TailscaleClient,
    TailscalePeer, TailscaleSettingsStore, TailscaleState as Client, TailscaleStatus, UpOptions,
};
use serde_json::{Value, json};
use tower::ServiceExt;

// ---- fake client ------------------------------------------------------------

#[derive(Clone)]
struct Fake {
    status: Arc<Mutex<TailscaleStatus>>,
    log: Arc<Mutex<Vec<String>>>,
    served: Arc<Mutex<Vec<ServedPort>>>,
    /// Kept options (`TailscaleSettingsStore`).
    kept: Arc<Mutex<Option<UpOptions>>>,
    /// SSH only takes the tailnet (`SshService`).
    ssh_tailnet_only: Arc<Mutex<bool>>,
}

impl Fake {
    fn new(state: Client) -> Self {
        Self {
            status: Arc::new(Mutex::new(TailscaleStatus::only(state))),
            log: Arc::default(),
            served: Arc::default(),
            kept: Arc::default(),
            ssh_tailnet_only: Arc::default(),
        }
    }
    fn calls(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }
}

#[async_trait]
impl TailscaleClient for Fake {
    async fn status(&self) -> Result<TailscaleStatus, DomainError> {
        Ok(self.status.lock().unwrap().clone())
    }
    async fn install(&self) -> Result<(), DomainError> {
        self.log.lock().unwrap().push("install".into());
        self.status.lock().unwrap().state = Client::NeedsLogin;
        Ok(())
    }
    async fn start_service(&self) -> Result<(), DomainError> {
        self.log.lock().unwrap().push("service".into());
        Ok(())
    }
    async fn up(&self, o: &UpOptions) -> Result<(), DomainError> {
        self.log.lock().unwrap().push(format!(
            "up key={:?} host={:?} ssh={} exit={} lan={}",
            o.auth_key.as_ref().map(|k| k.expose().to_owned()),
            o.hostname.as_ref().map(ToString::to_string),
            o.ssh,
            o.exit_node,
            o.advertise_lan
        ));
        Ok(())
    }
    async fn down(&self) -> Result<(), DomainError> {
        self.log.lock().unwrap().push("down".into());
        Ok(())
    }
    async fn logout(&self) -> Result<(), DomainError> {
        self.log.lock().unwrap().push("logout".into());
        Ok(())
    }
    async fn certificate(&self, _: &str) -> Result<Issued, DomainError> {
        Err(DomainError::Unavailable("tailscale"))
    }
    async fn served(&self) -> Result<Vec<ServedPort>, DomainError> {
        Ok(self.served.lock().unwrap().clone())
    }
    async fn ports_in_use(&self) -> Result<Vec<u16>, DomainError> {
        Ok(self.served.lock().unwrap().iter().map(|e| e.port).collect())
    }
    async fn serve(&self, e: &ServedPort) -> Result<(), DomainError> {
        self.log
            .lock()
            .unwrap()
            .push(format!("serve {} funnel={}", e.port, e.funnel));
        self.served.lock().unwrap().push(*e);
        Ok(())
    }
    async fn unserve(&self, port: u16) -> Result<(), DomainError> {
        self.log.lock().unwrap().push(format!("unserve {port}"));
        self.served.lock().unwrap().retain(|e| e.port != port);
        Ok(())
    }
}

#[async_trait]
impl TailscaleSettingsStore for Fake {
    async fn load(&self) -> Result<Option<UpOptions>, DomainError> {
        Ok(self.kept.lock().unwrap().clone())
    }
    async fn save(&self, o: &UpOptions) -> Result<(), DomainError> {
        *self.kept.lock().unwrap() = Some(o.clone());
        Ok(())
    }
}

#[async_trait]
impl SshService for Fake {
    async fn status(&self) -> Result<SshStatus, DomainError> {
        let only = *self.ssh_tailnet_only.lock().unwrap();
        Ok(SshStatus {
            installed: true,
            running: true,
            enabled_at_boot: true,
            tailnet_only: only,
        })
    }
    async fn set_running(&self, _: bool) -> Result<(), DomainError> {
        Ok(())
    }
    async fn set_tailnet_only(&self, _: bool) -> Result<(), DomainError> {
        Ok(())
    }
}

#[derive(Default)]
struct Exposures(Mutex<Vec<Exposure>>);

#[async_trait]
impl ExposureStore for Exposures {
    async fn list(&self) -> Result<Vec<Exposure>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn insert(
        &self,
        route_id: RouteId,
        mode: ExposureMode,
        port: ExposurePort,
        internal_port: u16,
    ) -> Result<Exposure, DomainError> {
        let mut all = self.0.lock().unwrap();
        let e = Exposure {
            id: i64::try_from(all.len()).unwrap() + 1,
            route_id,
            mode,
            port,
            internal_port,
        };
        all.push(e.clone());
        Ok(e)
    }
    async fn set_internal_port(&self, _: i64, _: u16) -> Result<(), DomainError> {
        Ok(())
    }
    async fn delete(&self, id: i64) -> Result<(), DomainError> {
        self.0.lock().unwrap().retain(|e| e.id != id);
        Ok(())
    }
}

struct Listeners;
#[async_trait]
impl ExposureListeners for Listeners {
    async fn open(&self, _: RouteId, _: Option<u16>) -> Result<u16, DomainError> {
        Ok(41_001)
    }
    fn close(&self, _: u16) {}
}

/// One route, id 1.
struct OneRoute;
#[async_trait]
impl RouteRepository for OneRoute {
    async fn list(&self) -> Result<Vec<Route>, DomainError> {
        Ok(vec![Route {
            id: 1,
            hostname: Hostname::parse("tv.example.com").unwrap(),
            target: Upstream::parse("http://127.0.0.1:8096").unwrap(),
            gate: true,
            app_id: None,
            enabled: true,
        }])
    }
    async fn find_enabled(&self, _: &Hostname) -> Result<Option<Route>, DomainError> {
        Ok(None)
    }
    async fn insert(&self, _: NewRoute) -> Result<Route, DomainError> {
        Err(DomainError::Conflict("read only".into()))
    }
    async fn update(&self, _: RouteId, _: RouteChange) -> Result<Route, DomainError> {
        Err(DomainError::Conflict("read only".into()))
    }
    async fn delete(&self, _: RouteId) -> Result<(), DomainError> {
        Err(DomainError::Conflict("read only".into()))
    }
}

fn state(fake: &Fake) -> TailscaleState {
    let client: Arc<dyn TailscaleClient> = Arc::new(fake.clone());
    let kept: Arc<dyn TailscaleSettingsStore> = Arc::new(fake.clone());
    let ssh: Arc<dyn SshService> = Arc::new(fake.clone());
    let exposures = Arc::new(Exposures::default());
    let lock = ExposureLock::default();
    TailscaleState {
        status: GetTailscaleStatus::new(client.clone()),
        install: InstallTailscale::new(client.clone()),
        start_service: StartTailscaleService::new(client.clone()),
        connect: ConnectTailscale::new(client.clone(), kept.clone()),
        disconnect: DisconnectTailscale::new(client.clone(), ssh.clone()),
        resume: ResumeTailscale::new(client.clone(), kept.clone()),
        settings: GetTailscaleSettings::new(client.clone(), kept.clone(), ssh.clone()),
        forget_key: ForgetTailscaleKey::new(kept),
        logout: LogoutTailscale::new(client.clone(), ssh),
        list_exposures: ListExposures::new(exposures.clone(), client.clone()),
        create_exposure: CreateExposure::new(
            exposures.clone(),
            client.clone(),
            Arc::new(Listeners),
            Arc::new(OneRoute),
            lock.clone(),
        ),
        delete_exposure: DeleteExposure::new(exposures, client, Arc::new(Listeners), lock),
    }
}

fn app(fake: &Fake) -> axum::Router {
    axum::Router::new().nest("/api/v1/tailscale", tailscale::routes(state(fake)))
}

async fn send(app: &axum::Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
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
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

// ---- tests ------------------------------------------------------------------

#[tokio::test]
async fn status_shows_the_tailnet() {
    let fake = Fake::new(Client::Running);
    {
        let mut s = fake.status.lock().unwrap();
        s.dns_name = Some("lar.tail1.ts.net".into());
        s.ips = vec!["100.64.0.1".parse().unwrap()];
        s.https_enabled = true;
        s.peers = vec![TailscalePeer {
            name: "phone".into(),
            dns_name: "phone.tail1.ts.net".into(),
            os: "iOS".into(),
            online: true,
            ips: vec!["100.64.0.3".parse().unwrap()],
        }];
    }
    let (status, json) = send(&app(&fake), "GET", "/api/v1/tailscale/status", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["state"], "running");
    assert_eq!(json["dnsName"], "lar.tail1.ts.net");
    assert_eq!(json["ips"], json!(["100.64.0.1"]));
    assert_eq!(json["httpsEnabled"], true);
    assert_eq!(json["peers"][0]["dnsName"], "phone.tail1.ts.net");
}

#[tokio::test]
async fn install_runs_once_in_the_background() {
    let fake = Fake::new(Client::NotInstalled);
    let app = app(&fake);
    let (status, _) = send(&app, "POST", "/api/v1/tailscale/install", None).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    for _ in 0..50 {
        if !fake.calls().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(fake.calls(), ["install"]);
    let (status, json) = send(&app, "POST", "/api/v1/tailscale/install", None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(json["code"], "conflict");
}

#[tokio::test]
async fn up_validates_and_passes_options() {
    let fake = Fake::new(Client::NeedsLogin);
    let app = app(&fake);
    for bad in [json!({ "authKey": "not-a-key" }), json!({ "hostname": "lar pi" })] {
        let (status, _) = send(&app, "POST", "/api/v1/tailscale/up", Some(bad)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    assert!(fake.calls().is_empty());

    let body = json!({ "authKey": "tskey-auth-k1-ABCdef123", "hostname": "LarOS", "ssh": true, "advertiseLan": true });
    let (status, _) = send(&app, "POST", "/api/v1/tailscale/up", Some(body)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = send(
        &app,
        "POST",
        "/api/v1/tailscale/up",
        Some(json!({ "authKey": "", "hostname": " " })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(
        fake.calls(),
        [
            r#"up key=Some("tskey-auth-k1-ABCdef123") host=Some("laros") ssh=true exit=false lan=true"#,
            "up key=None host=None ssh=false exit=false lan=false",
        ]
    );
}

#[tokio::test]
async fn actions_need_the_service() {
    let fake = Fake::new(Client::ServiceDown);
    let app = app(&fake);
    let (status, json) = send(&app, "POST", "/api/v1/tailscale/down", None).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(json["code"], "unavailable");
    let (status, _) = send(&app, "POST", "/api/v1/tailscale/service", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    fake.status.lock().unwrap().state = Client::Running;
    for uri in ["/api/v1/tailscale/down", "/api/v1/tailscale/logout"] {
        let (status, _) = send(&app, "POST", uri, None).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{uri}");
    }
    assert_eq!(fake.calls(), ["service", "down", "logout"]);
}

#[tokio::test]
async fn turns_off_and_back_on_with_the_kept_key() {
    let fake = Fake::new(Client::NeedsLogin);
    let app = app(&fake);
    let body = json!({ "authKey": "tskey-auth-k1-ABCdef123", "hostname": "lar-pi", "ssh": true, "rememberKey": true });
    let (status, _) = send(&app, "POST", "/api/v1/tailscale/up", Some(body)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, settings) = send(&app, "GET", "/api/v1/tailscale/settings", None).await;
    assert_eq!(
        settings,
        json!({ "saved": true, "hasKey": true, "hostname": "lar-pi", "ssh": true, "exitNode": false,
                "advertiseLan": false, "sshNeedsTailnet": false })
    );
    assert!(
        !settings.to_string().contains("tskey"),
        "the key never leaves the server"
    );

    fake.status.lock().unwrap().state = Client::Running;
    let (status, _) = send(&app, "POST", "/api/v1/tailscale/down", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    // Signed out meanwhile: turning back on signs in with the kept key and options.
    fake.status.lock().unwrap().state = Client::NeedsLogin;
    let (status, _) = send(&app, "POST", "/api/v1/tailscale/resume", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = send(&app, "DELETE", "/api/v1/tailscale/saved-key", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, settings) = send(&app, "GET", "/api/v1/tailscale/settings", None).await;
    assert_eq!(
        (settings["hasKey"].clone(), settings["ssh"].clone()),
        (json!(false), json!(true))
    );
    let up = r#"up key=Some("tskey-auth-k1-ABCdef123") host=Some("lar-pi") ssh=true exit=false lan=false"#;
    assert_eq!(fake.calls(), [up, "down", up]);
}

#[tokio::test]
async fn never_turns_off_under_tailnet_only_ssh() {
    let fake = Fake::new(Client::Running);
    *fake.ssh_tailnet_only.lock().unwrap() = true;
    let app = app(&fake);
    for uri in ["/api/v1/tailscale/down", "/api/v1/tailscale/logout"] {
        let (status, json) = send(&app, "POST", uri, None).await;
        assert_eq!(status, StatusCode::CONFLICT, "{uri}");
        assert_eq!(json["code"], "tailscale_needed_by_ssh");
    }
    let (_, settings) = send(&app, "GET", "/api/v1/tailscale/settings", None).await;
    assert_eq!(settings["sshNeedsTailnet"], true);
    assert!(fake.calls().is_empty());
}

#[tokio::test]
async fn publishes_and_removes_apps() {
    let fake = Fake::new(Client::Running);
    let app = app(&fake);
    let funnel_unconfirmed = json!({ "routeId": 1, "mode": "funnel", "port": 10000 });
    let (status, _) = send(
        &app,
        "POST",
        "/api/v1/tailscale/exposures",
        Some(funnel_unconfirmed),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = send(
        &app,
        "POST",
        "/api/v1/tailscale/exposures",
        Some(json!({ "routeId": 2, "mode": "tailnet", "port": 8443 })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let body = json!({ "routeId": 1, "mode": "funnel", "port": 10000, "confirmFunnel": true });
    let (status, created) = send(&app, "POST", "/api/v1/tailscale/exposures", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(
        created,
        json!({ "id": 1, "routeId": 1, "mode": "funnel", "port": 10000, "active": true })
    );

    let (_, list) = send(&app, "GET", "/api/v1/tailscale/exposures", None).await;
    assert_eq!(list[0]["active"], true);
    let (status, _) = send(&app, "DELETE", "/api/v1/tailscale/exposures/1", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(fake.calls(), ["serve 10000 funnel=true", "unserve 10000"]);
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
    let fake = Fake::new(Client::Running);
    let app = protect(app(&fake), auth);
    for (method, uri) in [
        ("GET", "/api/v1/tailscale/status"),
        ("POST", "/api/v1/tailscale/install"),
        ("POST", "/api/v1/tailscale/service"),
        ("POST", "/api/v1/tailscale/up"),
        ("POST", "/api/v1/tailscale/down"),
        ("POST", "/api/v1/tailscale/logout"),
        ("GET", "/api/v1/tailscale/exposures"),
        ("POST", "/api/v1/tailscale/exposures"),
        ("DELETE", "/api/v1/tailscale/exposures/1"),
    ] {
        let (status, _) = send(&app, method, uri, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
    }
    assert!(fake.calls().is_empty());
}
