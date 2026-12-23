//! Prevent shared caches from storing responses from a signed-in app.

use axum::body::Body;
use axum::http::Response;
use axum::http::header::{self, HeaderMap, HeaderValue};

pub(super) fn protect_cache(res: &mut Response<Body>) {
    // Behind the gate an answer belongs to a signed-in user.
    let directives = private_cache_control(res.headers());
    if let Ok(value) = HeaderValue::from_str(&directives) {
        res.headers_mut().insert(header::CACHE_CONTROL, value);
    }
}

/// The app's `Cache-Control` with shared caching taken out: `public` and
/// `s-maxage` dropped, and `private` added unless `private` or `no-store` is there.
fn private_cache_control(headers: &HeaderMap) -> String {
    let mut kept: Vec<&str> = headers
        .get_all(header::CACHE_CONTROL)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .map(str::trim)
        .filter(|d| {
            let name = d.split('=').next().unwrap_or_default().trim();
            !d.is_empty() && !name.eq_ignore_ascii_case("public") && !name.eq_ignore_ascii_case("s-maxage")
        })
        .collect();
    let private = kept.iter().any(|d| {
        let name = d.split('=').next().unwrap_or_default().trim();
        name.eq_ignore_ascii_case("private") || name.eq_ignore_ascii_case("no-store")
    });
    if !private {
        kept.insert(0, "private");
    }
    kept.join(", ")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn cc(values: &[&str]) -> String {
        let mut h = HeaderMap::new();
        for v in values {
            h.append(header::CACHE_CONTROL, v.parse().unwrap());
        }
        private_cache_control(&h)
    }

    #[test]
    fn gated_answers_never_go_to_shared_caches() {
        assert_eq!(cc(&[]), "private");
        assert_eq!(cc(&["public, max-age=3600"]), "private, max-age=3600");
        assert_eq!(cc(&["max-age=60, s-maxage=600", "Public"]), "private, max-age=60");
        assert_eq!(cc(&["no-store"]), "no-store");
        assert_eq!(cc(&["private, max-age=5"]), "private, max-age=5");
    }
}
