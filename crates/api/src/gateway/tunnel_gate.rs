//! HTTPS redirects and cookies for the tunnel app sign-in exchange.

use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderMap, HeaderValue, Method, Response, StatusCode, header};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use lar_application::gateway::AppEntryTicket;
use lar_domain::auth::{SESSION_TTL, SessionDigest, SessionToken};
use lar_domain::gateway::{GateSessionBinding, Route};

use super::app_entry_params::{query, token};
use super::{GatewayState, TunnelGateway, app_entry, gate, proxy};

pub(crate) const ENTER_PATH: &str = "/.lar/enter";
const STATE: &str = "lar_gate_state";
// A sibling app can set an ordinary domain cookie. The host-only proof must
// match it, and lets another tab reuse the state even outside the /.lar/ path.
const PROOF: &str = "__Host-lar_gate_state";
/// Long enough to type a password and a code on the LarOS name in between.
const STATE_AGE: u64 = 600;

pub(super) fn challenge(tunnel: &TunnelGateway, route: &Route, laros: &str, req: &Request) -> Response<Body> {
    if !gate::accepts_html(req) {
        return response(StatusCode::UNAUTHORIZED, "Sign in to LarOS to use this app.");
    }
    let state = match browser_proof(req.headers()).map_or_else(|| tunnel.tokens.new_token(), Ok) {
        Ok(state) => state,
        Err(_) => return response(StatusCode::SERVICE_UNAVAILABLE, "Could not start app sign-in."),
    };
    let next = entry_next(req.uri().path_and_query().map(|p| p.as_str()));
    let binding = URL_SAFE_NO_PAD.encode(SessionDigest::of(&state).as_bytes());
    let mut res = redirect(&format!(
        "https://{laros}{}?host={}&next={}&state={binding}",
        app_entry::PATH,
        route.hostname,
        gate::encode(&next),
    ));
    set_state(
        res.headers_mut(),
        &URL_SAFE_NO_PAD.encode(state.as_bytes()),
        STATE_AGE,
    );
    res
}

pub(super) async fn enter(
    gateway: &GatewayState,
    tunnel: &TunnelGateway,
    route: &Route,
    req: Request,
    claims: Option<AppEntryTicket>,
    binding: GateSessionBinding<'_>,
) -> Response<Body> {
    let params = query::<2>(req.uri(), ["ticket", "next"]);
    let next = entry_next(params.as_ref().map(|[_, next]| next.as_str()));
    let mut res = match valid_claims(&req, route, params.is_some(), claims) {
        Some(claims) if claims.revision == binding.revision => {
            finish(gateway, tunnel, route, &next, claims, binding).await
        }
        _ => failed(&next),
    };
    private(&mut res);
    res
}

fn valid_claims(
    req: &Request,
    route: &Route,
    params_valid: bool,
    claims: Option<AppEntryTicket>,
) -> Option<AppEntryTicket> {
    let claims = claims?;
    if req.method() != Method::GET || !params_valid || claims.host != route.hostname {
        return None;
    }
    let proof = SessionDigest::of(&browser_proof(req.headers())?);
    let scoped = gate::cookie_pairs(req.headers())
        .filter(|(name, _)| *name == STATE)
        .filter_map(|(_, value)| token(value))
        .any(|value| SessionDigest::of(&value) == proof);
    (scoped && claims.state == proof).then_some(claims)
}

async fn finish(
    gateway: &GatewayState,
    tunnel: &TunnelGateway,
    route: &Route,
    next: &str,
    claims: AppEntryTicket,
    binding: GateSessionBinding<'_>,
) -> Response<Body> {
    let Ok(session) = tunnel
        .open
        .execute(&route.hostname, &claims.parent, binding)
        .await
    else {
        return failed(next);
    };
    if let Ok(Some(user)) = tunnel
        .authenticate
        .execute(&session, &route.hostname, binding.app_id)
        .await
        && gate::may_use(gateway, &user, route).await
    {
        let mut res = redirect(next);
        let value = URL_SAFE_NO_PAD.encode(session.as_bytes());
        append_cookie(
            res.headers_mut(),
            &gate::set_cookie(&value, SESSION_TTL.as_secs(), true),
        );
        if !tunnel.tickets.pending(&claims.host, &claims.state) {
            set_state(res.headers_mut(), "", 0);
        }
        return res;
    }
    // The access rules or the parent might have changed since the ticket was issued.
    let _ = tunnel.close.execute(&session, &route.hostname).await;
    failed(next)
}

fn failed(next: &str) -> Response<Body> {
    // A link, not a redirect: a browser that refuses the cookies would loop.
    gate::notice_page(
        StatusCode::UNAUTHORIZED,
        "The sign-in to this app expired.",
        "Try again",
        next,
    )
}

/// Answers the paths under `/.lar/` on an app's address. The password is only ever typed on
/// the LarOS name: the app shares this origin and could read a form shown here.
pub(super) async fn own_path(
    gateway: &GatewayState,
    tunnel: &TunnelGateway,
    route: &Route,
    req: Request,
) -> Response<Body> {
    let mut res = match (req.method(), req.uri().path()) {
        // Pages and bookmarks from when the form lived here: the app's own challenge follows.
        (&Method::GET, "/.lar/login") => {
            let next = query::<1>(req.uri(), ["next"]);
            redirect(&entry_next(next.as_ref().map(|[next]| next.as_str())))
        }
        (&Method::GET | &Method::POST, "/.lar/logout") => {
            if let Some(token) = gate::read_token(req.headers()) {
                let closed = tunnel.close.execute(&token, &route.hostname).await;
                // Cookies from the old form hold an ordinary session.
                if closed.is_err() || gateway.logout.execute(&token).await.is_err() {
                    return response(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "Could not sign out of the app.",
                    );
                }
            }
            let mut res = gate::notice_page(
                StatusCode::OK,
                "You signed out of this app.",
                "Open it again",
                "/",
            );
            append_cookie(res.headers_mut(), &gate::set_cookie("", 0, true));
            res
        }
        _ => proxy::page(StatusCode::NOT_FOUND, "Not found."),
    };
    private(&mut res);
    res
}

fn browser_proof(headers: &HeaderMap) -> Option<SessionToken> {
    gate::cookie_pairs(headers).find_map(|(key, value)| (key == PROOF).then(|| token(value)).flatten())
}

fn set_state(headers: &mut HeaderMap, value: &str, age: u64) {
    for (name, path) in [(STATE, "/.lar/"), (PROOF, "/")] {
        append_cookie(
            headers,
            &format!("{name}={value}; HttpOnly; Secure; SameSite=Lax; Path={path}; Max-Age={age}"),
        );
    }
}

fn append_cookie(headers: &mut HeaderMap, cookie: &str) {
    if let Ok(mut value) = HeaderValue::from_str(cookie) {
        value.set_sensitive(true);
        headers.append(header::SET_COOKIE, value);
    }
}

pub(super) fn entry_next(next: Option<&str>) -> String {
    let safe = gate::safe_next(next);
    // Browsers normalize dot segments, including percent-encoded dots. A
    // return path must never revisit the gate or the app-entry endpoint.
    let path = safe.split(['?', '#']).next().unwrap_or("/");
    let mut stack = Vec::new();
    for segment in path.split('/') {
        match segment.to_ascii_lowercase().replace("%2e", ".").as_str() {
            "." => {}
            ".." => {
                stack.pop();
            }
            _ => stack.push(segment),
        }
    }
    let path = stack.join("/");
    if path.starts_with(gate::PREFIX) || path == app_entry::PATH {
        "/".into()
    } else {
        safe
    }
}

pub(super) fn private(res: &mut Response<Body>) {
    res.headers_mut()
        .insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
}

pub(super) fn redirect(location: &str) -> Response<Body> {
    let mut res = gate::redirect(StatusCode::FOUND, location);
    private(&mut res);
    if let Some(value) = res.headers_mut().get_mut(header::LOCATION) {
        value.set_sensitive(true);
    }
    res
}

pub(super) fn response(status: StatusCode, message: &str) -> Response<Body> {
    let mut res = proxy::page(status, message);
    private(&mut res);
    res
}
