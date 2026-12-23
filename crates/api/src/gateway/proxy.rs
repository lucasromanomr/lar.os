//! Forwards one request to an app and streams the answer back, WebSocket included.

use std::net::IpAddr;
use std::time::Duration;

use axum::body::Body;
use axum::http::header::{self, HeaderMap, HeaderName, HeaderValue};
use axum::http::{Request, Response, StatusCode, Uri};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::{TokioExecutor, TokioIo};
use lar_domain::gateway::Upstream;

use super::{body_sent, gate};

/// How long an app may take to send its response headers. Bodies are not limited.
const HEADERS_TIMEOUT: Duration = Duration::from_secs(60);

/// Pooled HTTP/1 client to the apps.
#[derive(Clone)]
pub struct Upstreams {
    client: Client<HttpConnector, Body>,
}

impl std::fmt::Debug for Upstreams {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Upstreams").finish_non_exhaustive()
    }
}

impl Default for Upstreams {
    fn default() -> Self {
        let mut connector = HttpConnector::new();
        connector.set_connect_timeout(Some(Duration::from_secs(5)));
        connector.set_nodelay(true);
        Self {
            client: Client::builder(TokioExecutor::new()).build(connector),
        }
    }
}

/// What the gateway knows about the client, for the `X-Forwarded-*` headers.
#[derive(Debug, Clone, Copy)]
pub struct ClientInfo {
    pub ip: IpAddr,
    pub https: bool,
}

/// Headers that describe one hop and never cross the proxy (RFC 9110 §7.6.1).
const HOP_BY_HOP: [&str; 8] = [
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "proxy-connection",
    "te",
    "trailer",
    "transfer-encoding",
];

pub async fn forward(
    upstreams: &Upstreams,
    target: &Upstream,
    client: ClientInfo,
    mut req: Request<Body>,
) -> Response<Body> {
    let websocket = is_websocket(req.headers());
    let path = req.uri().path_and_query().map_or("/", |p| p.as_str());
    let uri: Uri = match format!("http://{}{path}", target.authority()).parse() {
        Ok(uri) => uri,
        Err(_) => return page(StatusCode::BAD_REQUEST, "Bad request"),
    };
    let client_upgrade = websocket.then(|| hyper::upgrade::on(&mut req));

    let (mut parts, body) = req.into_parts();
    let original_host = parts.headers.get(header::HOST).cloned();
    clean_request_headers(&mut parts.headers, websocket);
    set_forwarded(&mut parts.headers, client, original_host);
    parts.uri = uri;
    // Apps behind the gateway speak HTTP/1.1, whatever the browser used.
    parts.version = axum::http::Version::HTTP_11;
    let (body, body_sent) = body_sent::watch(body);
    let outgoing = Request::from_parts(parts, body);

    // The header timeout starts once the body is out: an app may answer only
    // after reading a long upload, and bodies have no time limit.
    let sending = upstreams.client.request(outgoing);
    tokio::pin!(sending);
    let answered = tokio::select! {
        answer = &mut sending => Ok(answer),
        _ = body_sent => tokio::time::timeout(HEADERS_TIMEOUT, &mut sending).await,
    };
    let mut response = match answered {
        Ok(Ok(response)) => response,
        Ok(Err(e)) => {
            tracing::warn!(target = %target, error = %e, "app did not answer");
            return page(
                StatusCode::BAD_GATEWAY,
                "The app is not answering. It may be stopped or still starting.",
            );
        }
        Err(_) => return page(StatusCode::GATEWAY_TIMEOUT, "The app took too long to answer."),
    };

    if let (Some(client_upgrade), StatusCode::SWITCHING_PROTOCOLS) = (client_upgrade, response.status()) {
        let app_upgrade = hyper::upgrade::on(&mut response);
        tokio::spawn(async move {
            match tokio::try_join!(client_upgrade, app_upgrade) {
                Ok((client_io, app_io)) => {
                    let (mut a, mut b) = (TokioIo::new(client_io), TokioIo::new(app_io));
                    // Ends when either side closes; errors here are ordinary disconnects.
                    let _ = tokio::io::copy_bidirectional(&mut a, &mut b).await;
                }
                Err(e) => tracing::debug!(error = %e, "websocket upgrade failed"),
            }
        });
        let (parts, _) = response.into_parts();
        return Response::from_parts(parts, Body::empty());
    }

    let (mut parts, body) = response.into_parts();
    strip_hop_by_hop(&mut parts.headers);
    Response::from_parts(parts, Body::new(body))
}

pub(super) fn is_websocket(headers: &HeaderMap) -> bool {
    let has = |name: HeaderName, token: &str| {
        headers
            .get_all(name)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(','))
            .any(|t| t.trim().eq_ignore_ascii_case(token))
    };
    has(header::UPGRADE, "websocket") && has(header::CONNECTION, "upgrade")
}

fn strip_hop_by_hop(headers: &mut HeaderMap) {
    // Names listed in `Connection` are hop-by-hop too.
    let listed: Vec<HeaderName> = headers
        .get_all(header::CONNECTION)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .filter_map(|t| HeaderName::from_bytes(t.trim().as_bytes()).ok())
        .collect();
    for name in listed {
        headers.remove(name);
    }
    for name in HOP_BY_HOP {
        headers.remove(name);
    }
    headers.remove(header::UPGRADE);
}

fn clean_request_headers(headers: &mut HeaderMap, websocket: bool) {
    strip_hop_by_hop(headers);
    if websocket {
        headers.insert(header::CONNECTION, HeaderValue::from_static("upgrade"));
        headers.insert(header::UPGRADE, HeaderValue::from_static("websocket"));
    }
    // LarOS's own credentials stay with LarOS.
    gate::strip_lar_cookies(headers);
    for name in [
        "x-forwarded-for",
        "x-forwarded-proto",
        "x-forwarded-host",
        "x-real-ip",
        "forwarded",
    ] {
        headers.remove(name);
    }
}

fn set_forwarded(headers: &mut HeaderMap, client: ClientInfo, host: Option<HeaderValue>) {
    if let Ok(ip) = HeaderValue::from_str(&client.ip.to_string()) {
        headers.insert("x-forwarded-for", ip.clone());
        headers.insert("x-real-ip", ip);
    }
    let proto = if client.https { "https" } else { "http" };
    headers.insert("x-forwarded-proto", HeaderValue::from_static(proto));
    if let Some(host) = host {
        headers.insert("x-forwarded-host", host);
    }
}

/// A small plain page for gateway errors, so a browser shows something readable.
pub fn page(status: StatusCode, message: &str) -> Response<Body> {
    let html = format!(
        "<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width\">\
         <title>{code}</title><body style=\"font:16px system-ui;margin:3rem auto;max-width:32rem;padding:0 1rem\">\
         <h1 style=\"font-size:1.25rem\">{code}</h1><p>{msg}</p>",
        code = status.as_u16(),
        msg = gate::escape(message),
    );
    let mut res = Response::new(Body::from(html));
    *res.status_mut() = status;
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn hop_by_hop_and_connection_listed_headers_are_removed() {
        let mut h = HeaderMap::new();
        h.insert(
            header::CONNECTION,
            HeaderValue::from_static("keep-alive, x-secret"),
        );
        h.insert("x-secret", HeaderValue::from_static("1"));
        h.insert("keep-alive", HeaderValue::from_static("timeout=5"));
        h.insert("x-app", HeaderValue::from_static("kept"));
        strip_hop_by_hop(&mut h);
        assert_eq!(h.len(), 1);
        assert!(h.contains_key("x-app"));
    }

    #[test]
    fn forwarded_headers_are_replaced_not_trusted() {
        let mut h = HeaderMap::new();
        h.insert("x-forwarded-for", HeaderValue::from_static("6.6.6.6"));
        h.insert("forwarded", HeaderValue::from_static("for=6.6.6.6"));
        clean_request_headers(&mut h, false);
        let client = ClientInfo {
            ip: "192.168.0.7".parse().unwrap(),
            https: false,
        };
        set_forwarded(&mut h, client, Some(HeaderValue::from_static("tv.example.com")));
        assert_eq!(h["x-forwarded-for"], "192.168.0.7");
        assert_eq!(h["x-forwarded-proto"], "http");
        assert_eq!(h["x-forwarded-host"], "tv.example.com");
        assert!(!h.contains_key("forwarded"));
    }

    #[test]
    fn websocket_needs_both_headers() {
        let mut h = HeaderMap::new();
        h.insert(header::UPGRADE, HeaderValue::from_static("WebSocket"));
        assert!(!is_websocket(&h));
        h.insert(
            header::CONNECTION,
            HeaderValue::from_static("keep-alive, Upgrade"),
        );
        assert!(is_websocket(&h));
    }
}
