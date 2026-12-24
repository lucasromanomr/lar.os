//! A LarOS router using the real gateway and local test ports.

use super::*;
use axum::Extension;
use lar_api::gateway::{CloudflareRequest, TunnelGateway};
use lar_application::certificates::{AnswerHttpChallenge, Http01Tokens};
use lar_application::cloudflare::{ListAppPublicHosts, ResolveTunnelHost};
use lar_domain::apps::{AppId, AppRepository, AppSource, InstalledApp, WebScheme};
use lar_domain::auth::SessionReach;
use lar_domain::cloudflare::{AppAddressScope, AppAddressSettings, Publication};

#[path = "../../support/app_address_names.rs"]
mod address_names;

pub(super) struct Fixture {
    pub h: Harness,
    pub clock: Arc<TestClock>,
    pub sessions: Arc<Sessions>,
    pub settings: Arc<Settings>,
    pub apps: Arc<Apps>,
    pub publications: Arc<Publications>,
    pub names: Arc<address_names::Names>,
    pub public_hosts: ListAppPublicHosts,
}

impl Fixture {
    pub async fn new() -> Self {
        Self::with_scope(LAR, "example.com").await
    }

    pub async fn with_scope(laros: &str, zone: &str) -> Self {
        let mut h = harness();
        let clock = Arc::new(TestClock::default());
        let sessions = Arc::new(Sessions::default());
        let settings = Arc::new(Settings {
            settings: AppAddressSettings {
                scope: AppAddressScope::new(host(laros), host(zone)).unwrap(),
                zone_id: "z1".into(),
                tunnel_id: "t1".into(),
                origin: "http://127.0.0.1:3000".into(),
                dns_record_id: None,
                created_ingress: false,
                auto_new_apps: true,
            },
            off: Default::default(),
            fail: Default::default(),
        });
        let publications = Arc::new(Publications::default());
        publications.0.lock().unwrap().push(publication(laros, None));
        let apps = Arc::new(Apps::default());
        let authenticate = Authenticate::new(sessions.clone(), clock.clone());
        h.auth.authenticate = authenticate.clone();
        h.gateway.authenticate = authenticate;
        h.auth.logout = Logout::new(sessions.clone());
        h.gateway.logout = h.auth.logout.clone();
        h.gateway.trust.set_cloudflare(true);
        let names = Arc::new(address_names::Names::new(
            settings.clone(),
            publications.clone(),
            h.routes.clone(),
            apps.clone(),
        ));
        let resolver = ResolveTunnelHost::new(names.clone(), 3000);
        h.gateway.tunnel = Some(TunnelGateway::new(
            resolver.clone(),
            sessions.clone(),
            clock.clone(),
            Arc::new(Tokens::default()),
        ));
        let fixture = Self {
            h,
            clock,
            sessions,
            settings,
            apps,
            publications,
            names,
            public_hosts: ListAppPublicHosts::new(resolver),
        };
        let port = spawn_echo().await.port();
        fixture.install("notes", port).await;
        fixture.install("music", port).await;
        fixture
    }

    pub async fn install(&self, id: &str, port: u16) {
        self.apps
            .save(&InstalledApp {
                id: AppId::parse(id).unwrap(),
                name: id.to_owned(),
                icon: None,
                web_port: Some(port),
                web_path: "/".into(),
                web_scheme: WebScheme::Http,
                source: AppSource::Custom,
                version: None,
                installed_at: self.clock.now(),
                notes: Default::default(),
            })
            .await
            .unwrap();
        self.names.bump_revision();
    }

    pub async fn uninstall(&self, id: &AppId) {
        assert!(self.apps.delete(id).await.unwrap());
        self.names.bump_revision();
    }

    pub fn set_addresses_off(&self, off: bool) {
        self.settings.off.store(off, Ordering::Relaxed);
        self.names.bump_revision();
    }

    pub fn router(&self, tunnel: bool) -> axum::Router {
        let peer = if tunnel { [127, 0, 0, 1] } else { [192, 168, 0, 10] };
        self.front()
            .layer(MockConnectInfo(SocketAddr::from((peer, 50000))))
    }

    pub fn front(&self) -> axum::Router {
        let proofs = Http01Tokens::default();
        proofs.insert("pending-proof", "acme proof");
        let lar = axum::Router::new()
            .merge(lar_api::certificates::challenge_routes(AnswerHttpChallenge::new(
                proofs,
            )))
            .nest("/api/v1/auth", lar_api::auth::routes(self.h.auth.clone()))
            .merge(protect(
                axum::Router::new().route("/api/test/session", get(|| async { "session" })),
                self.h.auth.clone(),
            ))
            .fallback(|tunnel: Option<Extension<CloudflareRequest>>| async move {
                tunnel.map_or_else(
                    || "lar web".into(),
                    |Extension(t)| format!("lar web at {}", t.host),
                )
            });
        gateway::front(lar, self.h.gateway.clone())
    }

    /// A LarOS session opened on the public address.
    pub fn parent_cookie(&self, role: Role, duration: Duration) -> String {
        self.cookie_at(SessionReach::Internet, role, duration)
    }

    pub fn cookie_at(&self, reach: SessionReach, role: Role, duration: Duration) -> String {
        let token = SessionToken::from_bytes([200; 32]).reaching(reach);
        self.sessions
            .add_parent(&token, role, self.clock.now() + duration);
        format!("lar_session={}", URL_SAFE_NO_PAD.encode(token.as_bytes()))
    }

    pub async fn request(&self, request: axum::http::request::Builder) -> axum::response::Response {
        self.router(true)
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap()
    }
}

pub(super) fn publication(name: &str, route_id: Option<RouteId>) -> Publication {
    Publication {
        id: route_id.unwrap_or(1),
        hostname: host(name),
        zone_id: "z1".into(),
        dns_record_id: None,
        route_id,
        created_route: false,
    }
}

pub(super) async fn spawn_echo() -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = axum::Router::new()
        .route(
            "/hop",
            get(move || async move {
                (
                    StatusCode::FOUND,
                    [(header::LOCATION, format!("http://{addr}/inside?x=1"))],
                )
            }),
        )
        .route(
            "/ws",
            get(|headers: HeaderMap, ws: WebSocketUpgrade| async move {
                let cookie = headers
                    .get(header::COOKIE)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("-")
                    .to_owned();
                ws.on_upgrade(|mut socket| async move {
                    if let Some(Ok(AxumMessage::Text(t))) = socket.recv().await {
                        let _ = socket
                            .send(AxumMessage::Text(format!("echo {t}; {cookie}").into()))
                            .await;
                    }
                })
            }),
        )
        .fallback(|headers: HeaderMap| async move {
            let mut res = axum::response::Response::new(Body::from(
                headers
                    .get(header::COOKIE)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("-")
                    .to_owned(),
            ));
            for (name, value) in [
                ("x-frame-options", "DENY"),
                (
                    "content-security-policy",
                    "default-src 'self'; frame-ancestors 'none'",
                ),
                ("content-security-policy", "frame-ancestors 'self'"),
                ("set-cookie", "lar_session=app-value"),
                ("set-cookie", "LAR_GATE_STATE=app-value"),
                ("set-cookie", "app=value"),
                ("cache-control", "public, max-age=600, s-maxage=100"),
            ] {
                res.headers_mut().append(name, value.parse().unwrap());
            }
            res
        });
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    addr
}
