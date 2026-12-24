//! Reject browser writes to an app address from the other names of its domain.

use std::net::Ipv6Addr;

use axum::extract::Request;
use axum::http::uri::{Authority, Scheme};
use axum::http::{Method, header};
use lar_domain::cloudflare::AppAddressScope;
use lar_domain::gateway::Hostname;

use super::proxy;

/// Whether `req` could be another page of the same site acting with this app's sign-in.
/// Every name of the domain counts, not only LarOS's: cookies follow the whole site.
/// An app that must take writes from another name is published by hand instead.
pub(super) fn blocks(req: &Request, scope: &AppAddressScope, destination: &Hostname) -> bool {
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
    let same_site = headers
        .get_all("sec-fetch-site")
        .iter()
        .any(|value| value.as_bytes().eq_ignore_ascii_case(b"same-site"));
    if origin.is_none_or(|value| value == "null") {
        // A browser may send an opaque origin even though it still sends same-site cookies.
        return same_site;
    }
    let Some(authority) = origin.and_then(|value| origin_authority(value.to_str().ok()?)) else {
        return true;
    };
    // Other sites pass: browsers leave this app's cookie out of their writes.
    match Hostname::parse(authority.host()) {
        Ok(origin) => &origin != destination && (same_site || scope.contains(&origin)),
        Err(_) => same_site,
    }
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
