//! The `lar_session` cookie: reading the token and building `Set-Cookie` values.

use axum::http::HeaderMap;
use axum::http::header::COOKIE;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use lar_domain::auth::{SESSION_TTL, SessionToken};

const NAME: &str = "lar_session";

/// The session token the browser sent, if any. A malformed cookie counts as none.
pub fn read_token(headers: &HeaderMap) -> Option<SessionToken> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().strip_prefix(NAME)?.strip_prefix('='))
        .find_map(|value| {
            let bytes = URL_SAFE_NO_PAD.decode(value).ok()?;
            Some(SessionToken::from_bytes(bytes.try_into().ok()?))
        })
}

/// `Set-Cookie` value that hands the browser a new session.
pub fn session(token: &SessionToken, headers: &HeaderMap) -> String {
    let value = URL_SAFE_NO_PAD.encode(token.as_bytes());
    build(&value, SESSION_TTL.as_secs(), headers)
}

/// `Set-Cookie` value that makes the browser forget its session.
pub fn cleared(headers: &HeaderMap) -> String {
    build("", 0, headers)
}

fn build(value: &str, max_age: u64, headers: &HeaderMap) -> String {
    let mut cookie = format!("{NAME}={value}; HttpOnly; SameSite=Strict; Path=/; Max-Age={max_age}");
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

    #[test]
    fn round_trips_the_token() {
        let token = SessionToken::from_bytes([42; 32]);
        let set = session(&token, &HeaderMap::new());
        let pair = set.split(';').next().unwrap().to_owned();
        let mut map = HeaderMap::new();
        map.insert(COOKIE, format!("theme=dark; {pair}").parse().unwrap());
        assert_eq!(read_token(&map), Some(token));
    }

    #[test]
    fn malformed_or_missing_cookie_is_none() {
        assert_eq!(read_token(&HeaderMap::new()), None);
        assert_eq!(read_token(&headers(&[("cookie", "lar_session=!!!")])), None);
        assert_eq!(read_token(&headers(&[("cookie", "lar_session=AAAA")])), None);
        assert_eq!(read_token(&headers(&[("cookie", "lar_sessionx=AAAA")])), None);
    }

    #[test]
    fn secure_only_over_https() {
        let token = SessionToken::from_bytes([1; 32]);
        assert!(!session(&token, &HeaderMap::new()).contains("Secure"));
        let https = headers(&[("x-forwarded-proto", "https")]);
        assert!(session(&token, &https).ends_with("; Secure"));
        assert!(cleared(&https).contains("Max-Age=0"));
    }
}
