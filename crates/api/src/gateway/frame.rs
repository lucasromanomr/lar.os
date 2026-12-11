//! Frame listeners: one port per app that serves the app's page so a LarOS window
//! can show it, even when the app refuses frames or LarOS is on HTTPS and the app
//! is not. See `docs/features/app-page-windows.md`.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, Request};
use axum::http::header::{self, HeaderValue};
use axum::http::{Response, StatusCode};
use lar_domain::gateway::Upstream;

use super::ServedOverHttps;
use super::frame_headers::{self, LarOrigin};
use super::proxy::{self, ClientInfo, Upstreams};
use crate::network::ServerAddr;

/// Answers whether the app is reachable through this listener, readable by LarOS's page (CORS).
pub const CHECK_PATH: &str = "/.lar/frame-check";

/// Serves the app on `app_port` whatever the `Host` header says. The app is reached at the
/// address the browser itself used, so an app published on loopback only stays there.
/// Needs `ConnectInfo<SocketAddr>` and [`ServerAddr`] on every request.
pub fn frame_route(upstreams: Upstreams, app_port: u16, lar: LarOrigin) -> Router {
    Router::new().fallback(move |ConnectInfo(peer): ConnectInfo<SocketAddr>, req: Request| {
        let upstreams = upstreams.clone();
        async move {
            let Some(target) = target(&req, app_port) else {
                return proxy::page(StatusCode::BAD_GATEWAY, "This address can't show the app.");
            };
            if req.uri().path() == CHECK_PATH {
                return check(&target).await;
            }
            let host = host_of(&req);
            let client = ClientInfo {
                ip: peer.ip(),
                https: req.extensions().get::<ServedOverHttps>().is_some(),
            };
            let mut res = proxy::forward(&upstreams, &target, client, req).await;
            frame_headers::rewrite(res.headers_mut(), &host, app_port, lar);
            res
        }
    })
}

/// The app at the server address this connection reached; `None` outside the home network.
fn target(req: &Request, app_port: u16) -> Option<Upstream> {
    let ServerAddr(local) = *req.extensions().get::<ServerAddr>()?;
    let ip = match local.ip() {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4),
        v4 => v4,
    };
    let authority = match ip {
        IpAddr::V4(v4) => format!("{v4}:{app_port}"),
        IpAddr::V6(v6) => format!("[{v6}]:{app_port}"),
    };
    Upstream::parse(&format!("http://{authority}")).ok()
}

/// The host name the browser used, lower case, without port.
fn host_of(req: &Request) -> String {
    let raw = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default();
    let bare = match raw.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => raw.rsplit_once(':').map_or(raw, |(h, _)| h),
    };
    bare.to_ascii_lowercase()
}

/// 204 when the app accepts a connection, 502 otherwise; any page may read it.
async fn check(target: &Upstream) -> Response<Body> {
    let open = tokio::time::timeout(
        Duration::from_secs(3),
        tokio::net::TcpStream::connect(target.authority()),
    )
    .await
    .is_ok_and(|c| c.is_ok());
    let status = if open {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::BAD_GATEWAY
    };
    let mut res = Response::new(Body::empty());
    *res.status_mut() = status;
    res.headers_mut()
        .insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}
