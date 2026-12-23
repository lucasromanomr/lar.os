//! Answer headers of an app shown in a LarOS window through a frame listener:
//! the app's own refusal to be framed gives way to "LarOS's host may frame it",
//! and redirects to the app's own port stay on the frame listener.

use axum::http::Uri;
use axum::http::header::{self, HeaderMap, HeaderValue};

/// Where LarOS's own page is served, the only origin allowed to frame the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LarOrigin {
    /// Port of LarOS's HTTP listener.
    pub http_port: u16,
    /// Port of its HTTPS listener, when it has one.
    pub https_port: Option<u16>,
}

impl Default for LarOrigin {
    fn default() -> Self {
        Self {
            http_port: 80,
            https_port: None,
        }
    }
}

/// Rewrites `headers` for an answer served to `host` (the name the browser used,
/// without port) from the app listening on `app_port`.
pub fn rewrite(headers: &mut HeaderMap, host: &str, app_port: u16, lar: LarOrigin) {
    rewrite_with_policy(headers, host, app_port, frame_ancestors(host, lar));
}

/// Tunnel addresses can be framed only by the chosen HTTPS LarOS name.
pub(super) fn rewrite_tunnel(headers: &mut HeaderMap, host: &str, app_port: u16, laros: &str) {
    rewrite_with_policy(
        headers,
        host,
        app_port,
        format!("frame-ancestors https://{laros}"),
    );
}

fn rewrite_with_policy(headers: &mut HeaderMap, host: &str, app_port: u16, frame_policy: String) {
    headers.remove(header::X_FRAME_OPTIONS);
    drop_lar_cookies(headers);
    let policies: Vec<String> = headers
        .get_all(header::CONTENT_SECURITY_POLICY)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .filter_map(without_frame_ancestors)
        .collect();
    headers.remove(header::CONTENT_SECURITY_POLICY);
    for policy in policies {
        if let Ok(value) = HeaderValue::from_str(&policy) {
            headers.append(header::CONTENT_SECURITY_POLICY, value);
        }
    }
    if let Ok(value) = HeaderValue::from_str(&frame_policy) {
        headers.append(header::CONTENT_SECURITY_POLICY, value);
    }
    let location = headers.get(header::LOCATION).and_then(|v| v.to_str().ok());
    if let Some(local) = location.and_then(|l| local_location(l, host, app_port))
        && let Ok(value) = HeaderValue::from_str(&local)
    {
        headers.insert(header::LOCATION, value);
    }
}

/// Cookies are shared by every port of a host: an app must not set LarOS's own.
pub(super) fn drop_lar_cookies(headers: &mut HeaderMap) {
    let kept: Vec<HeaderValue> = headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter(|v| {
            let name = v.as_bytes().split(|b| *b == b'=').next().unwrap_or_default();
            !super::gate::is_laros_cookie(name)
        })
        .cloned()
        .collect();
    headers.remove(header::SET_COOKIE);
    for value in kept {
        headers.append(header::SET_COOKIE, value);
    }
}

/// The policy without its `frame-ancestors` directives; `None` when nothing is left.
fn without_frame_ancestors(policy: &str) -> Option<String> {
    let kept: Vec<&str> = policy
        .split(';')
        .map(str::trim)
        .filter(|d| {
            let name = d.split_whitespace().next().unwrap_or_default();
            !d.is_empty() && !name.eq_ignore_ascii_case("frame-ancestors")
        })
        .collect();
    (!kept.is_empty()).then(|| kept.join("; "))
}

/// Only LarOS's own page (its HTTP and HTTPS origins on `host`) may frame the app.
fn frame_ancestors(host: &str, lar: LarOrigin) -> String {
    // An IPv6 literal can't be a CSP host source: nothing may frame the app then.
    if host.contains(':') || host.is_empty() {
        return "frame-ancestors 'none'".to_owned();
    }
    let origin = |scheme: &str, port: u16, default: u16| {
        if port == default {
            format!("{scheme}://{host}")
        } else {
            format!("{scheme}://{host}:{port}")
        }
    };
    let mut sources = vec![origin("http", lar.http_port, 80)];
    sources.extend(lar.https_port.map(|port| origin("https", port, 443)));
    format!("frame-ancestors {}", sources.join(" "))
}

/// A redirect to the app's own port (on this host or on loopback) as a path, so
/// the browser stays on the frame listener.
fn local_location(location: &str, host: &str, app_port: u16) -> Option<String> {
    let uri: Uri = location.parse().ok()?;
    let authority = uri.authority()?;
    let same_host = authority.host().eq_ignore_ascii_case(host)
        || matches!(authority.host(), "127.0.0.1" | "localhost" | "[::1]");
    (same_host && authority.port_u16() == Some(app_port))
        .then(|| super::gate::safe_next(uri.path_and_query().map(|p| p.as_str())))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn rewritten(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for (name, value) in pairs {
            headers.append(*name, HeaderValue::from_static(value));
        }
        let lar = LarOrigin {
            http_port: 80,
            https_port: Some(8443),
        };
        rewrite(&mut headers, "pi.local", 8096, lar);
        headers
    }

    fn policies(headers: &HeaderMap) -> Vec<&str> {
        headers
            .get_all(header::CONTENT_SECURITY_POLICY)
            .iter()
            .map(|v| v.to_str().unwrap())
            .collect()
    }

    #[test]
    fn lets_laros_frame_the_app_and_keeps_the_rest_of_the_policy() {
        let headers = rewritten(&[
            ("x-frame-options", "SAMEORIGIN"),
            (
                "content-security-policy",
                "default-src 'self'; frame-ancestors 'none'",
            ),
            ("content-security-policy", "frame-ancestors 'self'"),
        ]);
        assert!(headers.get(header::X_FRAME_OPTIONS).is_none());
        assert_eq!(
            policies(&headers),
            [
                "default-src 'self'",
                "frame-ancestors http://pi.local https://pi.local:8443"
            ]
        );
    }

    #[test]
    fn the_app_can_not_set_laros_cookies() {
        let headers = rewritten(&[
            ("set-cookie", "lar_session=evil; Path=/api"),
            ("set-cookie", "Lar_Gate=evil"),
            ("set-cookie", "jellyfin=1; Path=/"),
        ]);
        let cookies: Vec<_> = headers.get_all(header::SET_COOKIE).iter().collect();
        assert_eq!(cookies, ["jellyfin=1; Path=/"]);
    }

    #[test]
    fn keeps_redirects_on_the_frame_listener() {
        let at = |location: &'static str| {
            rewritten(&[("location", location)])
                .get(header::LOCATION)
                .unwrap()
                .to_str()
                .unwrap()
                .to_owned()
        };
        assert_eq!(
            at("http://pi.local:8096/web/index.html?x=1"),
            "/web/index.html?x=1"
        );
        assert_eq!(at("http://127.0.0.1:8096"), "/");
        assert_eq!(at("/login"), "/login");
        assert_eq!(
            at("https://accounts.example.com/auth"),
            "https://accounts.example.com/auth"
        );
        assert_eq!(at("http://pi.local:9000/"), "http://pi.local:9000/");
    }

    #[test]
    fn an_ipv6_host_can_not_be_framed() {
        assert_eq!(
            frame_ancestors("fe80::1", LarOrigin::default()),
            "frame-ancestors 'none'"
        );
        assert_eq!(
            frame_ancestors(
                "pi.local",
                LarOrigin {
                    http_port: 3000,
                    https_port: Some(443)
                }
            ),
            "frame-ancestors http://pi.local:3000 https://pi.local"
        );
    }
}
