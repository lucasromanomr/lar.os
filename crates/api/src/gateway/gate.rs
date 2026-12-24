//! The sign-in gate in front of apps: the `lar_gate` cookie, the small login page
//! served at `/.lar/login` on the app's own host, and sign-out.

use axum::Form;
use axum::body::Body;
use axum::extract::{FromRequest, Query};
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::http::{Method, Request, Response, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use lar_application::auth::LoginOutcome;
use lar_domain::DomainError;
use lar_domain::auth::{SESSION_TTL, SessionReach, SessionToken, User};
use lar_domain::gateway::Route;
use serde::Deserialize;

use crate::auth::Reach;

use super::GatewayState;
use super::proxy::ClientInfo;

const COOKIE: &str = "lar_gate";
/// Paths under this prefix belong to the gate, not the app.
pub const PREFIX: &str = "/.lar/";

/// The gate session token on this request, if any. Malformed counts as none.
pub fn read_token(headers: &HeaderMap) -> Option<SessionToken> {
    cookie_pairs(headers)
        .filter(|(name, _)| *name == COOKIE)
        .find_map(|(_, value)| {
            let bytes = URL_SAFE_NO_PAD.decode(value).ok()?;
            Some(SessionToken::from_bytes(bytes.try_into().ok()?))
        })
}

pub(super) fn cookie_pairs(headers: &HeaderMap) -> impl Iterator<Item = (&str, &str)> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
}

/// Removes LarOS's session cookies before a request reaches an app.
pub fn strip_lar_cookies(headers: &mut HeaderMap) {
    let kept: Vec<String> = cookie_pairs(headers)
        .filter(|(name, _)| !is_laros_cookie(name.as_bytes()))
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    headers.remove(header::COOKIE);
    if let Ok(value) = HeaderValue::from_str(&kept.join("; "))
        && !kept.is_empty()
    {
        headers.insert(header::COOKIE, value);
    }
}

pub(super) fn is_laros_cookie(name: &[u8]) -> bool {
    let name = name.trim_ascii();
    [b"lar_".as_slice(), b"__host-lar_"].iter().any(|prefix| {
        name.get(..prefix.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
    })
}

pub(super) fn set_cookie(value: &str, max_age: u64, https: bool) -> String {
    // Lax, not Strict: the redirect back from the login page must carry it.
    let secure = if https { "; Secure" } else { "" };
    format!("{COOKIE}={value}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age}{secure}")
}

/// Whether a request already passed the gate.
pub async fn signed_in(state: &GatewayState, headers: &HeaderMap, reach: SessionReach) -> Option<User> {
    let token = read_token(headers)?.reaching(reach);
    state.authenticate.execute(&token).await.ok()
}

/// Whether `user` may use the app behind `route`: administrators every app, members only
/// the apps granted to them (`docs/features/app-access.md`). Routes made by hand, with no
/// app, are for administrators.
pub async fn may_use(state: &GatewayState, user: &User, route: &Route) -> bool {
    match state.app_access.execute(user).await {
        Ok(None) => true,
        Ok(Some(granted)) => route.app_id.as_deref().is_some_and(|id| granted.allows(id)),
        Err(e) => {
            tracing::warn!(error = %e, "could not read app access; refusing");
            false
        }
    }
}

/// Answer for a gated request without a session: browsers go to the login page.
pub fn challenge(req: &Request<Body>) -> Response<Body> {
    let accepts_html = req
        .headers()
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.contains("text/html"));
    if req.method() == Method::GET && accepts_html {
        let next = req.uri().path_and_query().map_or("/", |p| p.as_str());
        return redirect(StatusCode::FOUND, &format!("{PREFIX}login?next={}", encode(next)));
    }
    super::proxy::page(StatusCode::UNAUTHORIZED, "Sign in to LarOS to use this app.")
}

pub(super) fn accepts_html(req: &Request<Body>) -> bool {
    req.method() == Method::GET
        && !super::proxy::is_websocket(req.headers())
        && req
            .headers()
            .get_all(header::ACCEPT)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(','))
            .any(|value| {
                let mut parts = value.split(';');
                parts
                    .next()
                    .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("text/html"))
                    && !parts.any(|part| {
                        part.trim().split_once('=').is_some_and(|(k, v)| {
                            k.trim().eq_ignore_ascii_case("q") && v.trim().parse::<f32>().ok() == Some(0.0)
                        })
                    })
            })
}

#[derive(Debug, Deserialize)]
struct LoginQuery {
    next: Option<String>,
}

/// The password form, or the code form that follows it for two-factor users.
#[derive(Deserialize)]
struct LoginForm {
    #[serde(default)]
    username: String,
    #[serde(default)]
    password: String,
    challenge: Option<String>,
    code: Option<String>,
    next: Option<String>,
}

/// Handles everything under `/.lar/` on a gated host.
pub async fn handle(state: &GatewayState, client: ClientInfo, req: Request<Body>) -> Response<Body> {
    let path = req.uri().path().to_owned();
    let reach = Reach::of(req.extensions());
    match (req.method().clone(), path.as_str()) {
        (Method::GET, "/.lar/login") => {
            let next = Query::<LoginQuery>::try_from_uri(req.uri())
                .ok()
                .and_then(|q| q.0.next);
            login_page(StatusCode::OK, &safe_next(next.as_deref()), None)
        }
        (Method::POST, "/.lar/login") => {
            let Ok(Form(form)) = Form::<LoginForm>::from_request(req, &()).await else {
                return login_page(StatusCode::BAD_REQUEST, "/", Some("Fill in user and password."));
            };
            let next = safe_next(form.next.as_deref());
            sign_in(state, &client, reach, form, &next).await
        }
        (Method::POST | Method::GET, "/.lar/logout") => {
            if let Some(token) = read_token(req.headers())
                && let Err(e) = state.logout.execute(&token.reaching(reach)).await
            {
                tracing::warn!(error = %e, "gate sign-out failed");
            }
            let mut res = redirect(StatusCode::SEE_OTHER, &format!("{PREFIX}login"));
            if let Ok(v) = HeaderValue::from_str(&set_cookie("", 0, client.https)) {
                res.headers_mut().insert(header::SET_COOKIE, v);
            }
            res
        }
        _ => super::proxy::page(StatusCode::NOT_FOUND, "Not found."),
    }
}

/// Runs the password step, or the code step when the form carries a challenge.
async fn sign_in(
    state: &GatewayState,
    client: &ClientInfo,
    reach: SessionReach,
    form: LoginForm,
    next: &str,
) -> Response<Body> {
    let result = match (form.challenge, &state.finish_sign_in) {
        (Some(challenge), Some(finish)) => {
            let code = form.code.unwrap_or_default();
            match finish.execute(&challenge, &code, reach).await {
                Ok(signed_in) => Ok(signed_in),
                Err(e) if e.code() == Some("two_factor_wrong_code") => {
                    return code_page(StatusCode::UNAUTHORIZED, next, &challenge, Some("Wrong code."));
                }
                Err(e) if e.code().is_some() => {
                    return login_page(
                        StatusCode::UNAUTHORIZED,
                        next,
                        Some("Sign-in expired. Try again."),
                    );
                }
                Err(e) => Err(e),
            }
        }
        _ => match state
            .login
            .execute(&form.username, &form.password, client.ip, reach)
            .await
        {
            Ok(LoginOutcome::SignedIn(signed_in)) => Ok(signed_in),
            Ok(LoginOutcome::SecondFactor { challenge }) => {
                return code_page(StatusCode::OK, next, &challenge, None);
            }
            Err(e) => Err(e),
        },
    };
    match result {
        Ok(signed_in) => {
            let value = URL_SAFE_NO_PAD.encode(signed_in.token.as_bytes());
            let mut res = redirect(StatusCode::SEE_OTHER, next);
            if let Ok(v) = HeaderValue::from_str(&set_cookie(&value, SESSION_TTL.as_secs(), client.https)) {
                res.headers_mut().insert(header::SET_COOKIE, v);
            }
            res
        }
        Err(DomainError::RateLimited) => login_page(
            StatusCode::TOO_MANY_REQUESTS,
            next,
            Some("Too many attempts. Try again in a few minutes."),
        ),
        Err(DomainError::Unauthorized) => {
            login_page(StatusCode::UNAUTHORIZED, next, Some("Wrong user or password."))
        }
        Err(e) => {
            tracing::error!(error = %e, "gate sign-in failed");
            login_page(
                StatusCode::INTERNAL_SERVER_ERROR,
                next,
                Some("Something went wrong."),
            )
        }
    }
}

/// Only a local path: one leading `/`, never `//`, no backslash and no control
/// character anywhere. Browsers read `\` as `/` and drop tabs and newlines, so
/// `/\evil.example` or `/<tab>/evil.example` would leave for another host.
pub(super) fn safe_next(next: Option<&str>) -> String {
    match next {
        Some(n)
            if n.starts_with('/')
                && !n.starts_with("//")
                && !n.contains('\\')
                && !n.chars().any(char::is_control) =>
        {
            n.to_owned()
        }
        _ => "/".to_owned(),
    }
}

pub(super) fn redirect(status: StatusCode, location: &str) -> Response<Body> {
    let mut res = Response::new(Body::empty());
    *res.status_mut() = status;
    if let Ok(v) = HeaderValue::from_str(location) {
        res.headers_mut().insert(header::LOCATION, v);
    }
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

const FIELD: &str = "font:inherit;padding:.6rem;border:1px solid #d1d1d6;border-radius:.6rem";

fn login_page(status: StatusCode, next: &str, error: Option<&str>) -> Response<Body> {
    let fields = format!(
        "<input name=username autocomplete=username placeholder=User required style=\"{FIELD}\">\
<input name=password type=password autocomplete=current-password placeholder=Password required style=\"{FIELD}\">"
    );
    form_page(status, next, "Sign in to open this app.", &fields, error)
}

/// The second step for users with two-factor on: a code, sent with the sign-in's challenge.
fn code_page(status: StatusCode, next: &str, challenge: &str, error: Option<&str>) -> Response<Body> {
    let fields = format!(
        "<input name=code autocomplete=one-time-code inputmode=numeric autofocus placeholder=Code required style=\"{FIELD}\">\
<input type=hidden name=challenge value=\"{}\">",
        escape(challenge)
    );
    form_page(
        status,
        next,
        "Type the code from your authenticator app, or a recovery code.",
        &fields,
        error,
    )
}

fn form_page(
    status: StatusCode,
    next: &str,
    lead: &str,
    fields: &str,
    error: Option<&str>,
) -> Response<Body> {
    let error = error.map_or(String::new(), |e| {
        format!("<p role=alert style=\"color:#c0392b\">{}</p>", escape(e))
    });
    let form = format!(
        "<form method=post action=\"/.lar/login\" style=\"display:grid;gap:.75rem\">{error}{fields}\
<input type=hidden name=next value=\"{next}\">\
<button style=\"font:inherit;padding:.6rem;border:0;border-radius:.6rem;background:#0a84ff;color:#fff\">Sign in</button></form>",
        next = escape(next),
    );
    card(status, lead, &form)
}

/// A message and one link that stays on this host, for when there is nothing to type.
pub(super) fn notice_page(status: StatusCode, lead: &str, link: &str, next: &str) -> Response<Body> {
    let link = format!("<a href=\"{}\">{}</a>", escape(next), escape(link));
    card(status, lead, &link)
}

/// LarOS's own small page on an app's host. `body` is HTML that is already escaped.
fn card(status: StatusCode, lead: &str, body: &str) -> Response<Body> {
    let html = format!(
        "<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content=\"width=device-width\">\
<title>LarOS</title><body style=\"font:16px system-ui;margin:0;min-height:100vh;display:grid;place-items:center;background:#f2f2f7;color:#1c1c1e\">\
<main style=\"background:#fff;padding:2rem;border-radius:1.25rem;width:min(20rem,90vw);display:grid;gap:.75rem;box-shadow:0 8px 30px #0001\">\
<h1 style=\"font-size:1.25rem;margin:0\">LarOS</h1><p style=\"margin:0;color:#6e6e73\">{lead}</p>{body}</main>",
        lead = escape(lead),
    );
    let mut res = Response::new(Body::from(html));
    *res.status_mut() = status;
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; frame-ancestors 'none'",
        ),
    );
    res
}

/// HTML-escapes text for element content and quoted attributes.
pub fn escape(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '&' => "&amp;".to_owned(),
            '<' => "&lt;".to_owned(),
            '>' => "&gt;".to_owned(),
            '"' => "&quot;".to_owned(),
            '\'' => "&#39;".to_owned(),
            c => c.to_string(),
        })
        .collect()
}

/// Percent-encodes a query value (everything but unreserved characters).
pub(super) fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                (b as char).to_string()
            }
            b => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn next_must_stay_on_this_host() {
        assert_eq!(safe_next(Some("/web/index.html?x=1")), "/web/index.html?x=1");
        for bad in [
            "//evil.com",
            "/\\evil.com",
            "https://evil.com",
            "evil",
            "/a\r\nSet-Cookie: x",
            "/\t/evil.example",
            "/\n/evil.example",
            "/\u{7f}x",
            "/a/\\b",
        ] {
            assert_eq!(safe_next(Some(bad)), "/", "{bad}");
        }
        assert_eq!(safe_next(None), "/");
    }

    #[test]
    fn lar_cookies_never_reach_the_app() {
        let mut h = HeaderMap::new();
        h.insert(
            header::COOKIE,
            HeaderValue::from_static("lar_gate=abc; theme=dark; lar_session=x"),
        );
        strip_lar_cookies(&mut h);
        assert_eq!(h[header::COOKIE], "theme=dark");
        let mut only = HeaderMap::new();
        only.insert(header::COOKIE, HeaderValue::from_static("lar_gate=abc"));
        strip_lar_cookies(&mut only);
        assert!(!only.contains_key(header::COOKIE));
    }

    #[test]
    fn reads_the_gate_token() {
        let token = SessionToken::from_bytes([7; 32]);
        let mut h = HeaderMap::new();
        let v = format!("a=b; {COOKIE}={}", URL_SAFE_NO_PAD.encode(token.as_bytes()));
        h.insert(header::COOKIE, HeaderValue::from_str(&v).unwrap());
        assert_eq!(read_token(&h), Some(token));
        h.insert(header::COOKIE, HeaderValue::from_static("lar_gate=short"));
        assert_eq!(read_token(&h), None);
    }

    #[test]
    fn escapes_and_encodes() {
        assert_eq!(escape("\"><script>"), "&quot;&gt;&lt;script&gt;");
        assert_eq!(encode("/a b?c=d&e"), "/a%20b%3Fc%3Dd%26e");
    }
}
