//! The `lar_share_unlock` cookie: an unlock grant scoped to one link's path.

use axum::http::HeaderMap;
use axum::http::header::COOKIE;
use lar_domain::share_links::{ShareToken, UNLOCK_TTL};

use super::PUBLIC_PREFIX;

const NAME: &str = "lar_share_unlock";

/// The grant the browser sent, if any. A malformed cookie counts as none.
pub fn read(headers: &HeaderMap) -> Option<ShareToken> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().strip_prefix(NAME)?.strip_prefix('='))
        .find_map(ShareToken::parse)
}

/// `Set-Cookie` for `grant`, sent back only on requests for link `token`.
/// `token` must be a parsed [`ShareToken`] text, so it cannot inject attributes.
pub fn grant(token: &ShareToken, grant: &ShareToken, headers: &HeaderMap) -> String {
    let mut cookie = format!(
        "{NAME}={}; HttpOnly; SameSite=Strict; Path={PUBLIC_PREFIX}/{}; Max-Age={}",
        grant.to_text(),
        token.to_text(),
        UNLOCK_TTL.as_secs()
    );
    // Only adds `Secure`; set by the gateway for HTTPS requests (see auth::cookie).
    if headers
        .get("x-forwarded-proto")
        .is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"https"))
    {
        cookie.push_str("; Secure");
    }
    cookie
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn round_trips_and_is_scoped_to_the_link() {
        let token = ShareToken::from_bytes([1; 32]);
        let g = ShareToken::from_bytes([2; 32]);
        let set = grant(&token, &g, &HeaderMap::new());
        assert!(set.contains(&format!("Path=/api/public/share/{}", token.to_text())));
        assert!(set.contains("HttpOnly; SameSite=Strict") && !set.contains("Secure"));
        let pair = set.split(';').next().unwrap();
        let mut h = HeaderMap::new();
        h.insert(COOKIE, format!("a=b; {pair}").parse().unwrap());
        assert_eq!(read(&h), Some(g));
        h.insert(COOKIE, "lar_share_unlock=nope".parse().unwrap());
        assert_eq!(read(&h), None);
    }
}
