//! Reject browser writes between automatic app addresses on the same site.

use std::net::Ipv6Addr;

use axum::extract::Request;
use axum::http::uri::{Authority, Scheme};
use axum::http::{Method, header};
use lar_application::cloudflare::TunnelAddressView;
use lar_domain::cloudflare::TunnelHost;
use lar_domain::gateway::Hostname;

use super::proxy;

pub(super) fn blocks(
    req: &Request,
    view: &TunnelAddressView,
    laros: &Hostname,
    destination: &Hostname,
) -> bool {
    if matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS)
        && !proxy::is_websocket(req.headers())
    {
        return false;
    }
    let headers = req.headers();
    let mut origins = headers.get_all(header::ORIGIN).iter();
    let origin = origins.next();
    if origins.next().is_some() {
        return true;
    }
    if origin.is_none_or(|value| value == "null") {
        // A browser may send an opaque origin even though it still sends same-site cookies.
        return headers
            .get_all("sec-fetch-site")
            .iter()
            .any(|value| value.as_bytes().eq_ignore_ascii_case(b"same-site"));
    }
    let Some(authority) = origin.and_then(|value| origin_authority(value.to_str().ok()?)) else {
        return true;
    };
    Hostname::parse(authority.host()).is_ok_and(|origin| {
        &origin != destination
            && (&origin == laros
                || match view.resolve(&origin) {
                    TunnelHost::AppAddress(_) => true,
                    TunnelHost::ExplicitRoute(route) => {
                        route.app_id.is_some() && view.is_published_gate(&route)
                    }
                    _ => false,
                })
    })
}

/// A serialized origin has one scheme and host with an optional numeric port.
fn origin_authority(value: &str) -> Option<Authority> {
    let (scheme, raw) = value.split_once("://")?;
    if !scheme.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        || scheme.parse::<Scheme>().is_err()
        || raw.contains(['@', ','])
    {
        return None;
    }
    let authority: Authority = raw.parse().ok()?;
    let host = authority.host();
    let suffix = raw.strip_prefix(host)?;
    if host.is_empty()
        || (!suffix.is_empty() && !suffix.strip_prefix(':').is_some_and(valid_port))
        || (host.starts_with('[') && host[1..host.len() - 1].parse::<Ipv6Addr>().is_err())
    {
        return None;
    }
    Some(authority)
}

fn valid_port(raw: &str) -> bool {
    raw.bytes().all(|byte| byte.is_ascii_digit()) && raw.parse::<u16>().is_ok()
}
