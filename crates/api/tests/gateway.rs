#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use lar_application::app_access::GetAppAccess;
use lar_domain::app_access::{AppAccessStore, GrantedApps};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::extract::ws::{Message as AxumMessage, WebSocketUpgrade};
use axum::http::{HeaderMap, Request, StatusCode, header};
use axum::routing::{any, get};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use lar_api::gateway::{self, GatewayState, Upstreams};
use lar_api::protect;
use lar_application::auth::{Authenticate, GetAuthStatus, Login, Logout, SetupAdmin};
use lar_application::gateway::{CreateRoute, DeleteRoute, ListRoutes, ProxyTrust, ResolveRoute, UpdateRoute};
use lar_domain::DomainError;
use lar_domain::auth::{
    Clock, Credentials, Password, PasswordHasher, SessionStore, SessionToken, TokenSource, User,
    UserRepository, Username,
};
use lar_domain::gateway::{Hostname, NewRoute, Route, RouteChange, RouteId, RouteRepository, Upstream};
use tower::ServiceExt;

// ---- fake ports -------------------------------------------------------------

#[derive(Default)]
struct Routes(Mutex<Vec<Route>>, std::sync::atomic::AtomicI64);

#[async_trait]
impl RouteRepository for Routes {
    async fn list(&self) -> Result<Vec<Route>, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn find_enabled(&self, h: &Hostname) -> Result<Option<Route>, DomainError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .find(|r| r.enabled && &r.hostname == h)
            .cloned())
    }
    async fn insert(&self, n: NewRoute) -> Result<Route, DomainError> {
        let mut all = self.0.lock().unwrap();
        if all.iter().any(|r| r.hostname == n.hostname) {
            return Err(DomainError::Conflict("taken".into()));
        }
        let r = Route {
            id: self.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1,
            hostname: n.hostname,
            target: n.target,
            gate: n.gate,
            app_id: n.app_id,
            enabled: true,
        };
        all.push(r.clone());
        Ok(r)
    }
    async fn update(&self, id: RouteId, c: RouteChange) -> Result<Route, DomainError> {
        let mut all = self.0.lock().unwrap();
        let r = all
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or(DomainError::NotFound("route".into()))?;
        if let Some(g) = c.gate {
            r.gate = g;
        }
        if let Some(e) = c.enabled {
            r.enabled = e;
        }
        if let Some(t) = c.target {
            r.target = t;
        }
        Ok(r.clone())
    }
    async fn delete(&self, id: RouteId) -> Result<(), DomainError> {
        let mut all = self.0.lock().unwrap();
        let before = all.len();
        all.retain(|r| r.id != id);
        if all.len() == before {
            return Err(DomainError::NotFound("route".into()));
        }
        Ok(())
    }
}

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

struct PlainHasher;
#[async_trait]
impl PasswordHasher for PlainHasher {
    async fn hash(&self, p: &Password) -> Result<String, DomainError> {
        Ok(format!("h:{}", p.as_str()))
    }
    async fn verify(&self, p: &str, hash: Option<&str>) -> Result<bool, DomainError> {
        Ok(hash == Some(format!("h:{p}").as_str()))
    }
}

/// The password of `lucas`, drawn for each run.
static PASSWORD: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    use std::hash::{BuildHasher, RandomState};
    format!("pw-{:016x}", RandomState::new().hash_one(0))
});

/// One user `lucas` with [`PASSWORD`]; sessions in memory.
struct Accounts {
    user: Credentials,
    sessions: Mutex<Vec<SessionToken>>,
}

impl Default for Accounts {
    fn default() -> Self {
        Self {
            user: Credentials {
                user: User {
                    id: 1,
                    username: Username::parse("lucas").unwrap(),
                    role: lar_domain::auth::Role::Admin,
                },
                password_hash: format!("h:{}", *PASSWORD),
            },
            sessions: Mutex::default(),
        }
    }
}

#[async_trait]
impl UserRepository for Accounts {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        Ok(true)
    }
    async fn create_first(&self, _: &Username, _: &str) -> Result<User, DomainError> {
        Err(DomainError::Conflict("already set up".into()))
    }
    async fn find_credentials(&self, u: &Username) -> Result<Option<Credentials>, DomainError> {
        Ok((u == &self.user.user.username).then(|| self.user.clone()))
    }
}

#[async_trait]
impl SessionStore for Accounts {
    async fn create(
        &self,
        t: &SessionToken,
        _: i64,
        _: SystemTime,
        _: SystemTime,
    ) -> Result<(), DomainError> {
        self.sessions.lock().unwrap().push(t.clone());
        Ok(())
    }
    async fn find_user(&self, t: &SessionToken, _: SystemTime) -> Result<Option<User>, DomainError> {
        Ok(self
            .sessions
            .lock()
            .unwrap()
            .contains(t)
            .then(|| self.user.user.clone()))
    }
    async fn delete(&self, t: &SessionToken) -> Result<(), DomainError> {
        self.sessions.lock().unwrap().retain(|s| s != t);
        Ok(())
    }
}

// ---- harness ----------------------------------------------------------------

struct Harness {
    routes: Arc<Routes>,
    gateway: GatewayState,
    auth: lar_api::auth::AuthState,
}

fn harness() -> Harness {
    let routes = Arc::new(Routes::default());
    let accounts = Arc::new(Accounts::default());
    let clock = Arc::new(FixedClock);
    let tokens = Arc::new(Tokens::default());
    let hasher = Arc::new(PlainHasher);
    let authenticate = Authenticate::new(accounts.clone(), clock.clone());
    let login = Login::new(
        accounts.clone(),
        hasher.clone(),
        accounts.clone(),
        clock.clone(),
        tokens.clone(),
    );
    let auth = lar_api::auth::AuthState {
        status: GetAuthStatus::new(accounts.clone(), authenticate.clone()),
        setup: SetupAdmin::new(accounts.clone(), hasher, accounts.clone(), clock, tokens),
        login: login.clone(),
        logout: Logout::new(accounts.clone()),
        authenticate: authenticate.clone(),
    };
    let gateway = GatewayState {
        list: ListRoutes::new(routes.clone()),
        create: CreateRoute::new(routes.clone()),
        update: UpdateRoute::new(routes.clone()),
        delete: DeleteRoute::new(routes.clone()),
        resolve: ResolveRoute::new(routes.clone()),
        login,
        finish_sign_in: None,
        logout: Logout::new(accounts),
        authenticate,
        upstreams: Upstreams::default(),
        trust: ProxyTrust::default(),
        tunnel: None,
        app_access: GetAppAccess::new(Arc::new(NoGrants)),
    };
    Harness {
        routes,
        gateway,
        auth,
    }
}

/// Members are granted nothing; the accounts here are administrators.
struct NoGrants;

#[async_trait::async_trait]
impl AppAccessStore for NoGrants {
    async fn granted(&self, _: i64) -> Result<GrantedApps, lar_domain::DomainError> {
        Ok(GrantedApps::default())
    }

    async fn replace(&self, _: i64, _: &GrantedApps) -> Result<(), lar_domain::DomainError> {
        Ok(())
    }
}

impl Harness {
    /// LarOS's own app (one API route plus a web fallback) behind the gateway front.
    fn app(&self) -> axum::Router {
        let lar = axum::Router::new()
            .route("/api/health", get(|| async { "ok" }))
            .merge(protect(
                axum::Router::new().nest("/api/v1/gateway", gateway::routes(self.gateway.clone())),
                self.auth.clone(),
            ))
            .fallback(|| async { "lar web" });
        gateway::front(lar, self.gateway.clone())
            .layer(MockConnectInfo(SocketAddr::from(([192, 168, 0, 10], 50000))))
    }

    async fn route(&self, host: &str, target: SocketAddr, gate: bool) {
        self.routes
            .insert(NewRoute {
                hostname: Hostname::parse(host).unwrap(),
                target: Upstream::parse(&format!("http://{target}")).unwrap(),
                gate,
                app_id: None,
            })
            .await
            .unwrap();
    }

    async fn session_cookie(&self) -> String {
        let token = self
            .auth
            .login
            .execute("lucas", &PASSWORD, [10, 0, 0, 1].into(), Default::default())
            .await
            .unwrap();
        let lar_application::auth::LoginOutcome::SignedIn(signed_in) = token else {
            panic!("no second factor in this test")
        };
        let token = signed_in.token;
        use base64::Engine;
        format!(
            "lar_session={}",
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(token.as_bytes())
        )
    }

    /// A signed-in `lar_gate` cookie, as the gate's own login would set.
    async fn gate_cookie(&self) -> String {
        self.session_cookie()
            .await
            .replacen("lar_session=", "lar_gate=", 1)
    }
}

/// A stand-in app: echoes what it received, and a WebSocket echo at `/ws`.
async fn spawn_app() -> SocketAddr {
    async fn echo(req: Request<Body>) -> String {
        let h: &HeaderMap = req.headers();
        let get = |n: &str| h.get(n).and_then(|v| v.to_str().ok()).unwrap_or("-").to_owned();
        format!(
            "{} {} xff={} proto={} host={} fhost={} cookie={} conn={}",
            req.method(),
            req.uri(),
            get("x-forwarded-for"),
            get("x-forwarded-proto"),
            get("host"),
            get("x-forwarded-host"),
            get("cookie"),
            get("connection"),
        )
    }
    let app = axum::Router::new()
        .route(
            "/ws",
            get(|ws: WebSocketUpgrade| async {
                ws.on_upgrade(|mut socket| async move {
                    while let Some(Ok(msg)) = socket.recv().await {
                        if let AxumMessage::Text(t) = msg {
                            let _ = socket.send(AxumMessage::Text(format!("echo {t}").into())).await;
                        }
                    }
                })
            }),
        )
        .fallback(any(echo));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    addr
}

fn req(method: &str, host: &str, uri: &str) -> axum::http::request::Builder {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::HOST, host)
}

async fn text(res: axum::response::Response) -> String {
    String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
}

// ---- route management ---------------------------------------------------------

#[tokio::test]
async fn managing_routes_needs_a_session() {
    let h = harness();
    let res = h
        .app()
        .oneshot(
            req("GET", "lar.local", "/api/v1/gateway/routes")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn creates_lists_updates_and_deletes_routes() {
    let h = harness();
    let cookie = h.session_cookie().await;
    let call = |method: &str, uri: &str, body: &str| {
        req(method, "192.168.0.2:3000", uri)
            .header(header::COOKIE, cookie.clone())
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_owned()))
            .unwrap()
    };
    let body = r#"{"hostname":"TV.Example.com","target":"http://127.0.0.1:8096"}"#;
    let res = h
        .app()
        .oneshot(call("POST", "/api/v1/gateway/routes", body))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let created: serde_json::Value = serde_json::from_str(&text(res).await).unwrap();
    assert_eq!(created["hostname"], "tv.example.com");
    assert_eq!(created["gate"], true);
    assert_eq!(created["appId"], serde_json::Value::Null);

    let again = h
        .app()
        .oneshot(call("POST", "/api/v1/gateway/routes", body))
        .await
        .unwrap();
    assert_eq!(again.status(), StatusCode::CONFLICT);

    let outside = r#"{"hostname":"x.example.com","target":"http://8.8.8.8:80"}"#;
    let res = h
        .app()
        .oneshot(call("POST", "/api/v1/gateway/routes", outside))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    let bad_name = r#"{"hostname":"*.example.com","target":"http://127.0.0.1:80"}"#;
    let res = h
        .app()
        .oneshot(call("POST", "/api/v1/gateway/routes", bad_name))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    let res = h
        .app()
        .oneshot(call("PATCH", "/api/v1/gateway/routes/1", r#"{"gate":false}"#))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let list = text(
        h.app()
            .oneshot(call("GET", "/api/v1/gateway/routes", ""))
            .await
            .unwrap(),
    )
    .await;
    assert!(list.contains(r#""gate":false"#), "{list}");

    let res = h
        .app()
        .oneshot(call("DELETE", "/api/v1/gateway/routes/1", ""))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NO_CONTENT);
    let res = h
        .app()
        .oneshot(call("DELETE", "/api/v1/gateway/routes/1", ""))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

// ---- front ----------------------------------------------------------------------

#[tokio::test]
async fn other_hosts_reach_lar_with_security_headers() {
    let h = harness();
    let res = h
        .app()
        .oneshot(
            req("GET", "192.168.0.2:3000", "/files")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.headers()["x-frame-options"], "DENY");
    assert_eq!(res.headers()["content-security-policy"], "frame-ancestors 'none'");
    assert_eq!(res.headers()["x-content-type-options"], "nosniff");
    assert!(res.headers().get("cache-control").is_none());
    assert_eq!(text(res).await, "lar web");

    let api = h
        .app()
        .oneshot(
            req("GET", "lar.local", "/api/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(api.headers()["cache-control"], "no-store");
}

#[tokio::test]
async fn open_route_is_proxied_with_clean_headers() {
    let h = harness();
    let app_addr = spawn_app().await;
    h.route("tv.example.com", app_addr, false).await;
    let res = h
        .app()
        .oneshot(
            req("POST", "TV.example.com:80", "/web/index.html?a=1&b=2")
                .header(header::COOKIE, "lar_session=abc; lar_gate=def; app=1")
                .header("x-forwarded-for", "6.6.6.6")
                .header("connection", "keep-alive")
                .body(Body::from("payload"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(
        res.headers().get("x-frame-options").is_none(),
        "LarOS headers stay off apps"
    );
    let echo = text(res).await;
    assert!(echo.starts_with("POST /web/index.html?a=1&b=2 "), "{echo}");
    assert!(echo.contains("xff=192.168.0.10 "), "{echo}");
    assert!(echo.contains("proto=http "), "{echo}");
    assert!(echo.contains("host=TV.example.com:80 "), "{echo}");
    assert!(echo.contains("fhost=TV.example.com:80 "), "{echo}");
    assert!(echo.contains("cookie=app=1 "), "{echo}");
}

#[tokio::test]
async fn disabled_route_falls_back_to_lar() {
    let h = harness();
    h.route("tv.example.com", spawn_app().await, false).await;
    h.routes
        .update(
            1,
            RouteChange {
                enabled: Some(false),
                ..RouteChange::default()
            },
        )
        .await
        .unwrap();
    let res = h
        .app()
        .oneshot(req("GET", "tv.example.com", "/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(text(res).await, "lar web");
}

#[tokio::test]
async fn stopped_app_gives_502() {
    let h = harness();
    // Bind then drop: nothing listens on this port any more.
    let free = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .unwrap()
        .local_addr()
        .unwrap();
    h.route("tv.example.com", free, false).await;
    let res = h
        .app()
        .oneshot(req("GET", "tv.example.com", "/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_GATEWAY);
}

#[tokio::test]
async fn gate_sends_browsers_to_login_and_refuses_others() {
    let h = harness();
    h.route("tv.example.com", spawn_app().await, true).await;
    let browser = req("GET", "tv.example.com", "/web/a?x=1")
        .header(header::ACCEPT, "text/html,application/xhtml+xml")
        .body(Body::empty())
        .unwrap();
    let res = h.app().oneshot(browser).await.unwrap();
    assert_eq!(res.status(), StatusCode::FOUND);
    assert_eq!(res.headers()["location"], "/.lar/login?next=/web/a%3Fx%3D1");

    let api = req("GET", "tv.example.com", "/api/items")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        h.app().oneshot(api).await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );

    // The main LarOS session is not a gate session.
    let main = req("GET", "tv.example.com", "/")
        .header(header::COOKIE, h.session_cookie().await)
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        h.app().oneshot(main).await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );

    let page = h
        .app()
        .oneshot(
            req("GET", "tv.example.com", "/.lar/login?next=//evil.com")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(page.status(), StatusCode::OK);
    assert_eq!(page.headers()["x-frame-options"], "DENY");
    let html = text(page).await;
    assert!(html.contains(r#"name=next value="/""#), "{html}");
}

#[tokio::test]
async fn gate_login_sets_a_cookie_that_opens_the_app() {
    let h = harness();
    h.route("tv.example.com", spawn_app().await, true).await;
    let form = |pass: &str| {
        req("POST", "tv.example.com", "/.lar/login")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(format!(
                "username=lucas&password={pass}&next=%2Fweb%2F"
            )))
            .unwrap()
    };
    let wrong = h.app().oneshot(form("nope")).await.unwrap();
    assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);

    let res = h.app().oneshot(form(&PASSWORD)).await.unwrap();
    assert_eq!(res.status(), StatusCode::SEE_OTHER);
    assert_eq!(res.headers()["location"], "/web/");
    let set = res.headers()[header::SET_COOKIE].to_str().unwrap().to_owned();
    assert!(
        set.starts_with("lar_gate=") && set.contains("HttpOnly") && set.contains("SameSite=Lax"),
        "{set}"
    );
    let cookie = set.split(';').next().unwrap().to_owned();

    let open = req("GET", "tv.example.com", "/web/")
        .header(header::COOKIE, cookie.clone())
        .body(Body::empty())
        .unwrap();
    let res = h.app().oneshot(open).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let echo = text(res).await;
    assert!(
        echo.contains("cookie=- "),
        "gate cookie must not reach the app: {echo}"
    );

    let out = req("POST", "tv.example.com", "/.lar/logout")
        .header(header::COOKIE, cookie.clone())
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        h.app().oneshot(out).await.unwrap().status(),
        StatusCode::SEE_OTHER
    );
    let after = req("GET", "tv.example.com", "/web/")
        .header(header::COOKIE, cookie)
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        h.app().oneshot(after).await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn websocket_passes_through() {
    let h = harness();
    h.route("tv.example.com", spawn_app().await, false).await;
    let front = h.app();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, front).await.unwrap() });

    let mut request = tokio_tungstenite::tungstenite::client::IntoClientRequest::into_client_request(
        format!("ws://{addr}/ws"),
    )
    .unwrap();
    request
        .headers_mut()
        .insert(header::HOST, "tv.example.com".parse().unwrap());
    let (mut ws, _) = tokio_tungstenite::connect_async(request).await.unwrap();
    ws.send(tokio_tungstenite::tungstenite::Message::Text("hi".into()))
        .await
        .unwrap();
    let reply = tokio::time::timeout(Duration::from_secs(5), ws.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(reply.into_text().unwrap().as_str(), "echo hi");
}

// ---- single-route listeners (Tailscale exposures) ---------------------------

#[tokio::test]
async fn single_route_serves_its_app_for_any_host_behind_the_gate() {
    let h = harness();
    // An open route still gets the gate here: through Funnel this is the internet.
    h.route("tv.example.com", spawn_app().await, false).await;
    let id = h.routes.list().await.unwrap()[0].id;
    let listener = |id| {
        gateway::single_route(h.gateway.clone(), id)
            .layer(MockConnectInfo(SocketAddr::from(([127, 0, 0, 1], 50000))))
    };

    let anonymous = listener(id)
        .oneshot(
            req("GET", "lar.tail1.ts.net:8443", "/api/x")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

    // The Host is the ts.net name, which matches no route: the listener ignores it.
    let res = listener(id)
        .oneshot(
            req("GET", "lar.tail1.ts.net:8443", "/web")
                .header(header::COOKIE, h.gate_cookie().await)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let echo = text(res).await;
    assert!(echo.starts_with("GET /web "), "{echo}");
    assert!(echo.contains("proto=https "), "Tailscale ends TLS: {echo}");

    let gone = listener(999)
        .oneshot(
            req("GET", "lar.tail1.ts.net:8443", "/")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(gone.status(), StatusCode::NOT_FOUND);
}

// ---- real client address behind local proxies ------------------------------

#[tokio::test]
async fn cf_connecting_ip_counts_only_from_loopback_with_a_tunnel() {
    let h = harness();
    h.route("tv.example.com", spawn_app().await, false).await;
    let from = |peer: [u8; 4]| {
        let lar = axum::Router::new().fallback(|| async { "lar web" });
        gateway::front(lar, h.gateway.clone()).layer(MockConnectInfo(SocketAddr::from((peer, 50000))))
    };
    let visit_over = |proto: &str| {
        req("GET", "tv.example.com", "/")
            .header("cf-connecting-ip", "203.0.113.7")
            .header("x-forwarded-proto", proto)
            .body(Body::empty())
            .unwrap()
    };
    let visit = || visit_over("https");

    // No tunnel configured: the header is ignored even from loopback.
    let echo = text(from([127, 0, 0, 1]).oneshot(visit()).await.unwrap()).await;
    assert!(
        echo.contains("xff=127.0.0.1 ") && echo.contains("proto=http "),
        "{echo}"
    );

    h.gateway.trust.set_cloudflare(true);
    let echo = text(from([127, 0, 0, 1]).oneshot(visit()).await.unwrap()).await;
    assert!(
        echo.contains("xff=203.0.113.7 ") && echo.contains("proto=https "),
        "{echo}"
    );
    // A visitor on plain HTTP stays plain HTTP (no `Secure` cookies).
    let echo = text(from([127, 0, 0, 1]).oneshot(visit_over("http")).await.unwrap()).await;
    assert!(
        echo.contains("xff=203.0.113.7 ") && echo.contains("proto=http "),
        "{echo}"
    );

    // Cloudflare never sees a home address: something on this machine made it up.
    let mut forged = visit();
    forged
        .headers_mut()
        .insert("cf-connecting-ip", "192.168.0.99".parse().unwrap());
    let echo = text(from([127, 0, 0, 1]).oneshot(forged).await.unwrap()).await;
    assert!(echo.contains("xff=127.0.0.1 "), "{echo}");

    // From the network it is always a forgery.
    let echo = text(from([192, 168, 0, 10]).oneshot(visit()).await.unwrap()).await;
    assert!(echo.contains("xff=192.168.0.10 "), "{echo}");
}

#[tokio::test]
async fn single_route_takes_the_client_from_tailscale() {
    let h = harness();
    h.route("tv.example.com", spawn_app().await, false).await;
    let id = h.routes.list().await.unwrap()[0].id;
    let app = gateway::single_route(h.gateway.clone(), id)
        .layer(MockConnectInfo(SocketAddr::from(([127, 0, 0, 1], 50000))));
    let res = app
        .oneshot(
            req("GET", "lar.tail1.ts.net:8443", "/")
                .header(header::COOKIE, h.gate_cookie().await)
                .header("x-forwarded-for", "6.6.6.6, 100.64.0.3")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let echo = text(res).await;
    assert!(echo.contains("xff=100.64.0.3 "), "{echo}");
}

#[tokio::test]
async fn the_name_lar_answers_on_cannot_become_a_route() {
    let h = harness();
    let cookie = h.session_cookie().await;
    let res = h
        .app()
        .oneshot(
            req("POST", "Lar.Example.com:443", "/api/v1/gateway/routes")
                .header(header::COOKIE, cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"hostname":"lar.example.com","target":"http://127.0.0.1:8096"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn gated_answers_are_private_to_caches() {
    let h = harness();
    h.route("tv.example.com", spawn_app().await, true).await;
    h.route("open.example.com", spawn_app().await, false).await;
    let cookie = h.session_cookie().await.replace("lar_session=", "lar_gate=");
    let gated = req("GET", "tv.example.com", "/")
        .header(header::COOKIE, cookie)
        .body(Body::empty())
        .unwrap();
    let res = h.app().oneshot(gated).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()[header::CACHE_CONTROL], "private");
    let open = req("GET", "open.example.com", "/").body(Body::empty()).unwrap();
    let res = h.app().oneshot(open).await.unwrap();
    assert!(res.headers().get(header::CACHE_CONTROL).is_none());
}

#[tokio::test]
async fn acme_challenges_reach_lar_even_on_a_routed_name() {
    let h = harness();
    h.route("home.example.com", spawn_app().await, true).await;
    let res = h
        .app()
        .oneshot(
            req("GET", "home.example.com", "/.well-known/acme-challenge/tok")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    // Lar's fallback answers here; the app (or its gate) never sees the request.
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(text(res).await, "lar web");
}

#[path = "gateway/tunnel/mod.rs"]
mod tunnel;

#[allow(dead_code)] // Some fixtures here also serve the standalone apps tests.
#[path = "support/apps_read_state.rs"]
mod apps_read_state;
