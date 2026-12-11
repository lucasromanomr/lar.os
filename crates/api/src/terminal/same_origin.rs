//! Cross-site WebSocket check for the terminal. Browsers attach the session
//! cookie to a WebSocket opened by any page, and CORS does not apply to
//! WebSockets; `SameSite=Strict` does not help either, since a page on another
//! port of the same host is still "same site". So the upgrade is accepted only
//! from a page served by Lar itself: same host and port as the request.

use axum::http::HeaderMap;
use axum::http::header::{HOST, ORIGIN};

/// `true` when the `Origin` header names the host the request was sent to
/// (`Host`, or `X-Forwarded-Host` set by a proxy in front of Lar).
///
/// A request without `Origin` passes: every browser sends it on a WebSocket
/// upgrade, and a client that is not a browser cannot ride on a victim's cookie.
/// Page scripts cannot set `Host` or `X-Forwarded-Host` on a WebSocket.
pub(crate) fn allowed(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(ORIGIN) else {
        return true;
    };
    let Some(authority) = origin
        .to_str()
        .ok()
        .and_then(|o| o.strip_prefix("https://").or_else(|| o.strip_prefix("http://")))
    else {
        return false; // "null" (sandboxed or file pages) or another scheme
    };
    [HOST.as_str(), "x-forwarded-host"]
        .iter()
        .filter_map(|name| headers.get(*name)?.to_str().ok())
        .any(|host| host.eq_ignore_ascii_case(authority))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (name, value) in pairs {
            h.insert(*name, value.parse().unwrap());
        }
        h
    }

    #[test]
    fn same_host_and_port_only() {
        assert!(allowed(&headers(&[
            ("host", "lar.local"),
            ("origin", "https://lar.local")
        ])));
        assert!(allowed(&headers(&[
            ("host", "Lar.Local:3000"),
            ("origin", "http://lar.local:3000")
        ])));
        assert!(allowed(&headers(&[("host", "lar.local")])));
        assert!(!allowed(&headers(&[
            ("host", "lar.local:3000"),
            ("origin", "http://lar.local:8080")
        ])));
        assert!(!allowed(&headers(&[
            ("host", "lar.local"),
            ("origin", "https://evil.example")
        ])));
        assert!(!allowed(&headers(&[("host", "lar.local"), ("origin", "null")])));
        assert!(!allowed(&headers(&[("origin", "https://lar.local")])));
    }

    #[test]
    fn a_proxy_may_name_the_public_host() {
        let h = headers(&[
            ("host", "127.0.0.1:3000"),
            ("x-forwarded-host", "pi.tail1234.ts.net"),
            ("origin", "https://pi.tail1234.ts.net"),
        ]);
        assert!(allowed(&h));
    }
}
