//! Canonical authority and scheme of a request from the trusted connector.

use axum::extract::Request;
use axum::http::{HeaderMap, header};
use lar_domain::cloudflare::parse_tunnel_host;
use lar_domain::gateway::Hostname;

/// Set by gateway dispatch after validating Cloudflare's visitor and authority.
#[derive(Debug, Clone)]
pub struct CloudflareRequest {
    /// The canonical request name, shared by resolution and the gate.
    pub host: Hostname,
    /// The scheme used by the visitor at Cloudflare's edge.
    pub https: bool,
}

impl CloudflareRequest {
    pub(super) fn from_trusted_request(req: &Request) -> Option<Self> {
        let https = tunnel_https(req.headers());
        let mut headers = req.headers().get_all(header::HOST).iter();
        let host = headers.next().map(|value| value.to_str().ok());
        if headers.next().is_some() {
            return None;
        }
        let authority = req.uri().authority().map(|a| a.as_str());
        let canonical = |name: &str| {
            let host = parse_tunnel_host(name)?;
            let port = name
                .rsplit_once(':')
                .and_then(|(_, p)| p.parse::<u16>().ok())
                .unwrap_or(if https { 443 } else { 80 });
            Some((host, port))
        };
        let (host, port) = canonical(host.unwrap_or(authority)?)?;
        if authority.is_some_and(|a| canonical(a).is_none_or(|(name, p)| name != host || p != port)) {
            return None;
        }
        Some(Self { host, https })
    }
}

fn tunnel_https(headers: &HeaderMap) -> bool {
    // Cloudflare overwrites X-Forwarded-Proto with the visitor's protocol.
    // Treat duplicates, lists and disagreement with CF-Visitor as insecure.
    let mut values = headers.get_all("x-forwarded-proto").iter();
    if !values
        .next()
        .is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"https"))
        || values.next().is_some()
    {
        return false;
    }
    let mut visitors = headers.get_all("cf-visitor").iter();
    let Some(value) = visitors.next() else { return true };
    visitors.next().is_none()
        && serde_json::from_slice::<Visitor>(value.as_bytes()).is_ok_and(|v| v.scheme == "https")
}

#[derive(serde::Deserialize)]
struct Visitor {
    scheme: String,
}
