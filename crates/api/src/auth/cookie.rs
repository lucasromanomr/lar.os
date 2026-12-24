//! The `lar_session` cookie: reading the token and building `Set-Cookie` values.

use std::convert::Infallible;

use axum::extract::FromRequestParts;
use axum::http::header::{COOKIE, SET_COOKIE};
use axum::http::request::Parts;
use axum::http::{Extensions, HeaderMap, HeaderName};
use axum::response::AppendHeaders;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use lar_domain::auth::{SESSION_TTL, SessionReach, SessionToken};

const NAME: &str = "lar_session";

/// Where a request came from: the public address or the home network. The gateway marks
/// the requests of the Cloudflare tunnel; anything unmarked is home.
#[derive(Debug, Clone, Copy)]
pub struct Reach(pub SessionReach);

impl Reach {
    /// Reads the gateway's mark.
    pub fn of(extensions: &Extensions) -> SessionReach {
        extensions.get::<Self>().map_or(SessionReach::Home, |r| r.0)
    }
}

impl<S: Sync> FromRequestParts<S> for Reach {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        Ok(Self(Self::of(&parts.extensions)))
    }
}

/// The session token the browser sent, if any. A malformed cookie counts as none.
pub fn read_token(headers: &HeaderMap, reach: SessionReach) -> Option<SessionToken> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().strip_prefix(NAME)?.strip_prefix('='))
        .find_map(|value| {
            let bytes = URL_SAFE_NO_PAD.decode(value).ok()?;
            Some(SessionToken::from_bytes(bytes.try_into().ok()?).reaching(reach))
        })
}

/// The `Set-Cookie` headers a response carries: the session cookie itself and
/// the removal of the copy older versions scoped to `Path=/`.
pub type SetCookies = AppendHeaders<[(HeaderName, String); 2]>;

/// Only the API reads the session. Scoping the cookie to `/api` keeps it away
/// from anything else served on this host, such as an app opened on another
/// port of the same name (cookies are not isolated by port).
const PATH: &str = "/api";

/// `Set-Cookie` headers that hand the browser a new session.
pub fn session(token: &SessionToken, headers: &HeaderMap) -> SetCookies {
    let value = URL_SAFE_NO_PAD.encode(token.as_bytes());
    with_legacy_removed(build(&value, PATH, SESSION_TTL.as_secs(), headers), headers)
}

/// `Set-Cookie` headers that make the browser forget its session.
pub fn cleared(headers: &HeaderMap) -> SetCookies {
    with_legacy_removed(build("", PATH, 0, headers), headers)
}

/// Adds the removal of the `Path=/` cookie set before the session moved to
/// `/api`: a different path is a different cookie, which would otherwise keep
/// reaching every path of the host until it expired.
fn with_legacy_removed(cookie: String, headers: &HeaderMap) -> SetCookies {
    AppendHeaders([(SET_COOKIE, build("", "/", 0, headers)), (SET_COOKIE, cookie)])
}

fn build(value: &str, path: &str, max_age: u64, headers: &HeaderMap) -> String {
    let mut cookie = format!("{NAME}={value}; HttpOnly; SameSite=Strict; Path={path}; Max-Age={max_age}");
    if came_over_https(headers) {
        cookie.push_str("; Secure");
    }
    cookie
}

// shortcut: trusts X-Forwarded-Proto from anyone; it only adds `Secure`, so a forged
// header cannot weaken the cookie. Use the real scheme once LarOS serves HTTPS (stage 5a).
fn came_over_https(headers: &HeaderMap) -> bool {
    headers
        .get("x-forwarded-proto")
        .is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"https"))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use axum::http::HeaderValue;

    use super::*;

    fn headers(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (k, v) in pairs {
            map.append(*k, HeaderValue::from_static(v));
        }
        map
    }

    /// The `Set-Cookie` values, in order.
    fn values(set: SetCookies) -> Vec<String> {
        set.0.into_iter().map(|(_, v)| v).collect()
    }

    #[test]
    fn round_trips_the_token() {
        let token = SessionToken::from_bytes([42; 32]);
        let set = values(session(&token, &HeaderMap::new()));
        let pair = set[1].split(';').next().unwrap().to_owned();
        let mut map = HeaderMap::new();
        map.insert(COOKIE, format!("theme=dark; {pair}").parse().unwrap());
        assert_eq!(read_token(&map, SessionReach::Home), Some(token));
    }

    #[test]
    fn the_session_lives_under_api_and_the_old_root_cookie_goes() {
        let token = SessionToken::from_bytes([1; 32]);
        for set in [
            values(session(&token, &HeaderMap::new())),
            values(cleared(&HeaderMap::new())),
        ] {
            assert_eq!(
                set[0],
                "lar_session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0"
            );
            assert!(set[1].contains("; Path=/api; "), "{}", set[1]);
        }
        assert!(values(cleared(&HeaderMap::new()))[1].starts_with("lar_session=;"));
    }

    #[test]
    fn malformed_or_missing_cookie_is_none() {
        assert_eq!(read_token(&HeaderMap::new(), SessionReach::Home), None);
        assert_eq!(
            read_token(&headers(&[("cookie", "lar_session=!!!")]), SessionReach::Home),
            None
        );
        assert_eq!(
            read_token(&headers(&[("cookie", "lar_session=AAAA")]), SessionReach::Home),
            None
        );
        assert_eq!(
            read_token(&headers(&[("cookie", "lar_sessionx=AAAA")]), SessionReach::Home),
            None
        );
    }

    #[test]
    fn secure_only_over_https() {
        let token = SessionToken::from_bytes([1; 32]);
        assert!(
            values(session(&token, &HeaderMap::new()))
                .iter()
                .all(|v| !v.contains("Secure"))
        );
        let https = headers(&[("x-forwarded-proto", "https")]);
        for set in [values(session(&token, &https)), values(cleared(&https))] {
            assert!(set.iter().all(|v| v.ends_with("; Secure")), "{set:?}");
        }
        assert!(values(cleared(&https))[1].contains("Max-Age=0"));
    }
}
