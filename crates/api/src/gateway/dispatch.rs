use std::net::{IpAddr, SocketAddr};

use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::http::{Method, Response, StatusCode};
use axum::middleware::{self, Next};

use lar_domain::DomainError;
use lar_domain::auth::{ClientNetwork, SessionReach};
use lar_domain::cloudflare::publication_route_unavailable;
use lar_domain::gateway::{Route, RouteId};

use crate::auth::Reach;

use super::cache_control::protect_cache;
use super::proxy::{self, ClientInfo};
use super::tunnel_dispatch::{TunnelDispatch, not_found};
use super::{CloudflareRequest, GatewayState, app_entry, app_entry_params, gate, tunnel_gate};

/// Request extension set by the HTTPS listener, so the gateway knows the scheme
/// without trusting any header.
#[derive(Debug, Clone, Copy)]
pub struct ServedOverHttps;

/// Browsers refuse plain HTTP on this exact name for 30 days after each visit. Not longer,
/// and not for its subdomains: the owner may take the name off the tunnel one day.
const HSTS: &str = "max-age=2592000";

/// Path of ACME HTTP-01 proofs; never handed to an app.
const ACME_CHALLENGE_PREFIX: &str = "/.well-known/acme-challenge/";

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
    let visitor = cloudflare_visitor(&state, peer, req.headers());
    let path = req.uri().path();
    let app_entry = path == app_entry::PATH;
    let ticket_path = path == tunnel_gate::ENTER_PATH && req.uri().query().is_some();
    let acme_challenge = path.starts_with(ACME_CHALLENGE_PREFIX);
    let exact_challenge = matches!(*req.method(), Method::GET | Method::HEAD)
        && path
            .strip_prefix(ACME_CHALLENGE_PREFIX)
            .is_some_and(valid_challenge_token);
    let presented = state
        .tunnel
        .as_ref()
        .filter(|_| path == tunnel_gate::ENTER_PATH)
        .and_then(|tunnel| app_entry_params::read_ticket(req.uri(), &tunnel.tickets));
    let mut client = ClientInfo {
        ip: visitor.unwrap_or_else(|| peer.ip()),
        https: req.extensions().get::<ServedOverHttps>().is_some(),
    };
    let mut legacy_publications = None;
    if let Some(ip) = visitor {
        req.extensions_mut().insert(ConnectInfo(SocketAddr::new(ip, 0)));
        req.extensions_mut().insert(Reach(SessionReach::Internet));
        client.https = cloudflare_https(req.headers());
        let source = CloudflareRequest::from_trusted_request(&req);
        if let Some(source) = &source {
            req.extensions_mut().insert(source.clone());
        }
        // Allow only the challenge handler's actual route through the wildcard.
        if exact_challenge {
            if client.https {
                req.headers_mut()
                    .insert("x-forwarded-proto", HeaderValue::from_static("https"));
            }
            return laros_response(req, next, false).await;
        }
        if let Some(tunnel) = &state.tunnel {
            match tunnel.resolver.cached_routing_view().await {
                Ok(view) if view.snapshot.settings.is_some() => {
                    let Some(source) = &source else { return not_found() };
                    let dispatch = TunnelDispatch {
                        gateway: &state,
                        tunnel,
                        view: &view,
                        source,
                    };
                    return dispatch.dispatch(client, req, next, presented).await;
                }
                Ok(view) => {
                    legacy_publications = source.as_ref().map(|source| (source.host.clone(), view));
                }
                Err(e) => return lookup_failed(&e),
            }
        }
    }
    if app_entry || ticket_path {
        return not_found();
    }

    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .or_else(|| req.uri().authority().map(|a| a.as_str()))
        .unwrap_or_default();

    // Let's Encrypt checks HTTP-01 proofs on the domain itself, which may also be
    // an app's route: those requests always reach Lar's challenge handler.
    let route = if acme_challenge {
        Ok(None)
    } else {
        state.resolve.execute(host).await
    };
    if let (Some((host, view)), Ok(route)) = (legacy_publications, &route)
        && publication_route_unavailable(&host, route.as_slice(), &view.snapshot.publications)
    {
        return not_found();
    }
    match route {
        Ok(Some(route)) => serve_route(&state, &route, client, req).await,
        Ok(None) => {
            if client.https {
                req.headers_mut()
                    .insert("x-forwarded-proto", HeaderValue::from_static("https"));
            }
            // Cloudflare's certificate, valid everywhere; never for the local one.
            let public_https = visitor.is_some() && client.https;
            laros_response(req, next, public_https).await
        }
        Err(e) => lookup_failed(&e),
    }
}

fn valid_challenge_token(token: &str) -> bool {
    !token.is_empty()
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub(super) async fn laros_response(req: Request, next: Next, public_https: bool) -> Response<Body> {
    let api = req.uri().path().starts_with("/api/");
    let mut res = next.run(req).await;
    add_security_headers(res.headers_mut(), api);
    if public_https {
        res.headers_mut()
            .insert(header::STRICT_TRANSPORT_SECURITY, HeaderValue::from_static(HSTS));
    }
    res
}

pub(super) fn lookup_failed(error: &DomainError) -> Response<Body> {
    tracing::error!(error = %error, "route lookup failed");
    tunnel_gate::response(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Something went wrong on the server.",
    )
}

/// Hands `req` to the app behind `route`, after the sign-in gate when it has one.
pub(super) async fn serve_route(
    state: &GatewayState,
    route: &Route,
    client: ClientInfo,
    req: Request,
) -> Response<Body> {
    if route.gate {
        if req.uri().path().starts_with(gate::PREFIX) {
            return gate::handle(state, client, req).await;
        }
        let Some(user) = gate::signed_in(state, req.headers(), Reach::of(req.extensions())).await else {
            return gate::challenge(&req);
        };
        if !gate::may_use(state, &user, route).await {
            return proxy::page(
                StatusCode::FORBIDDEN,
                "Your account cannot use this app. Ask an administrator.",
            );
        }
    }
    let mut res = proxy::forward(&state.upstreams, &route.target, client, req).await;
    if route.gate {
        protect_cache(&mut res);
    }
    res
}

/// Serves one route whatever the `Host` header says, for the loopback listeners
/// Tailscale forwards to (see `docs/features/tailscale.md`). Tailscale ends
/// TLS before the listener, so the traffic counts as HTTPS. The sign-in gate
/// is always on here, whatever the route says: through Funnel this listener is
/// on the internet. Needs `ConnectInfo<SocketAddr>` from the server.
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
                    Some(route) => {
                        let gated = Route { gate: true, ..route };
                        serve_route(&state, &gated, client, req).await
                    }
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
/// the host network and is the only proxy that sends it). Cloudflare only ever sees internet
/// addresses, so a local one was made up on this machine and is ignored.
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
        .filter(|ip| !ClientNetwork::of(*ip).is_local())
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
