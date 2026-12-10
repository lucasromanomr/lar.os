use std::net::{IpAddr, SocketAddr};

use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::http::{Response, StatusCode};
use axum::middleware::{self, Next};

use lar_domain::gateway::{Route, RouteId};

use super::proxy::{self, ClientInfo};
use super::{GatewayState, gate};

/// Request extension set by the HTTPS listener, so the gateway knows the scheme
/// without trusting any header.
#[derive(Debug, Clone, Copy)]
pub struct ServedOverHttps;

/// Wraps the whole app (API and web UI): requests for a routed host name go to
/// that app; everything else reaches LarOS with its security headers added.
/// Apply it last, after the web fallback, so it sees every request.
pub fn front(app: Router, state: GatewayState) -> Router {
    app.layer(middleware::from_fn_with_state(state, dispatch))
}

/// Needs the server to provide `ConnectInfo<SocketAddr>`, like the sign-in route.
async fn dispatch(
    State(state): State<GatewayState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response<Body> {
    let mut req = req;
    let client = match cloudflare_visitor(&state, peer, req.headers()) {
        Some(ip) => {
            // Everything downstream (sign-in limits included) sees the visitor, not loopback.
            req.extensions_mut().insert(ConnectInfo(SocketAddr::new(ip, 0)));
            ClientInfo {
                ip,
                https: cloudflare_https(req.headers()),
            }
        }
        None => ClientInfo {
            ip: peer.ip(),
            https: req.extensions().get::<ServedOverHttps>().is_some(),
        },
    };
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .or_else(|| req.uri().authority().map(|a| a.as_str()))
        .unwrap_or_default();

    match state.resolve.execute(host).await {
        Ok(Some(route)) => serve_route(&state, &route, client, req).await,
        Ok(None) => {
            if client.https {
                // LarOS's own handlers read the scheme from here (e.g. the `Secure` cookie flag).
                req.headers_mut()
                    .insert("x-forwarded-proto", HeaderValue::from_static("https"));
            }
            let api = req.uri().path().starts_with("/api/");
            let mut res = next.run(req).await;
            add_security_headers(res.headers_mut(), api);
            res
        }
        Err(e) => {
            tracing::error!(error = %e, "route lookup failed");
            proxy::page(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Something went wrong on the server.",
            )
        }
    }
}

/// Hands `req` to the app behind `route`, after the sign-in gate when it has one.
async fn serve_route(
    state: &GatewayState,
    route: &Route,
    client: ClientInfo,
    req: Request,
) -> Response<Body> {
    if route.gate {
        if req.uri().path().starts_with(gate::PREFIX) {
            return gate::handle(state, client, req).await;
        }
        if !gate::signed_in(state, req.headers()).await {
            return gate::challenge(&req);
        }
    }
    proxy::forward(&state.upstreams, &route.target, client, req).await
}

/// Serves one route whatever the `Host` header says, for the loopback listeners
/// Tailscale forwards to (see `docs/features/tailscale.md`). Tailscale ends
/// TLS before the listener, so the traffic counts as HTTPS. Needs
/// `ConnectInfo<SocketAddr>` from the server.
pub fn single_route(state: GatewayState, route_id: RouteId) -> Router {
    Router::new().fallback(move |ConnectInfo(peer): ConnectInfo<SocketAddr>, req: Request| {
        let state = state.clone();
        async move {
            let mut req = req;
            let ip = tailscale_client(req.headers()).unwrap_or(peer.ip());
            req.extensions_mut().insert(ConnectInfo(SocketAddr::new(ip, 0)));
            let client = ClientInfo { ip, https: true };
            // shortcut: reads the route list per request; fine for the handful of routes a home has.
            match state.list.execute().await {
                Ok(routes) => match routes.into_iter().find(|r| r.id == route_id && r.enabled) {
                    Some(route) => serve_route(&state, &route, client, req).await,
                    None => proxy::page(StatusCode::NOT_FOUND, "This app is no longer published."),
                },
                Err(e) => {
                    tracing::error!(error = %e, "route lookup failed");
                    proxy::page(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "Something went wrong on the server.",
                    )
                }
            }
        }
    })
}

/// The visitor's address from `CF-Connecting-IP`, only for connections from
/// this machine while a Cloudflare tunnel is configured (the connector runs on
/// the host network and is the only proxy that sends it).
fn cloudflare_visitor(state: &GatewayState, peer: SocketAddr, headers: &HeaderMap) -> Option<IpAddr> {
    if !peer.ip().is_loopback() || !state.trust.cloudflare() {
        return None;
    }
    headers
        .get("cf-connecting-ip")?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// Whether the tunnel visitor came over HTTPS, from the `X-Forwarded-Proto`
/// the connector sets. Only read once [`cloudflare_visitor`] trusted the
/// request; a visitor on plain HTTP must not get `Secure` cookies.
fn cloudflare_https(headers: &HeaderMap) -> bool {
    headers
        .get_all("x-forwarded-proto")
        .iter()
        .next_back()
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("https"))
}

/// The client address Tailscale serve adds as the right-most `X-Forwarded-For`
/// entry. Only read on the loopback listeners that Tailscale alone forwards to.
fn tailscale_client(headers: &HeaderMap) -> Option<IpAddr> {
    let last = headers.get_all("x-forwarded-for").iter().next_back()?;
    last.to_str().ok()?.rsplit(',').next()?.trim().parse().ok()
}

/// Headers on every response LarOS itself sends (never on an app's).
fn add_security_headers(h: &mut HeaderMap, api: bool) {
    let mut set = |name: header::HeaderName, value: &'static str| {
        h.entry(name).or_insert(HeaderValue::from_static(value));
    };
    // Nobody may frame the dashboard to trick a signed-in admin into clicking.
    set(header::X_FRAME_OPTIONS, "DENY");
    set(header::CONTENT_SECURITY_POLICY, "frame-ancestors 'none'");
    set(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    set(header::REFERRER_POLICY, "same-origin");
    if api {
        // A cache in front (tunnel, CDN) must never keep one user's answers.
        set(header::CACHE_CONTROL, "no-store");
    }
}
