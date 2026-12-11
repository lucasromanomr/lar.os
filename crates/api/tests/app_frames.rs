//! Frame listener route (`lar_api::gateway::frame_route`): what reaches the app and what
//! the browser gets back.
#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{HeaderMap, Request, StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::any;
use http_body_util::BodyExt;
use lar_api::gateway::{FRAME_CHECK_PATH, LarOrigin, Upstreams, frame_route};
use lar_api::network::ServerAddr;
use tower::ServiceExt;

/// An app that refuses frames, redirects `/old` to its own address and echoes the cookies it got.
async fn spawn_app() -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = axum::Router::new().fallback(any(move |req: Request<Body>| async move {
        let h: &HeaderMap = req.headers();
        let cookie = h
            .get(header::COOKIE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("-")
            .to_owned();
        let mut res = format!("cookie={cookie}").into_response();
        let out = res.headers_mut();
        out.insert("x-frame-options", "DENY".parse().unwrap());
        out.insert(
            header::CONTENT_SECURITY_POLICY,
            "default-src 'self'; frame-ancestors 'none'".parse().unwrap(),
        );
        if req.uri().path() == "/old" {
            *res.status_mut() = StatusCode::FOUND;
            let to = format!("http://127.0.0.1:{}/new?a=1", addr.port());
            res.headers_mut().insert(header::LOCATION, to.parse().unwrap());
        }
        res
    }));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    addr
}

/// The frame route for `app_port`, as reached by the browser at `server` (the listener's address).
fn route(app_port: u16, server: SocketAddr) -> axum::Router {
    let lar = LarOrigin {
        http_port: 80,
        https_port: Some(443),
    };
    frame_route(Upstreams::default(), app_port, lar)
        .layer(axum::Extension(ServerAddr(server)))
        .layer(MockConnectInfo(SocketAddr::from(([192, 168, 0, 10], 50000))))
}

async fn call(app: &axum::Router, uri: &str, cookie: Option<&str>) -> axum::response::Response {
    let mut req = Request::builder().uri(uri).header(header::HOST, "lar.local:9001");
    if let Some(c) = cookie {
        req = req.header(header::COOKIE, c);
    }
    app.clone()
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

async fn text(res: axum::response::Response) -> String {
    String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
}

#[tokio::test]
async fn laros_cookies_never_reach_the_app() {
    let app = spawn_app().await;
    let frame = route(app.port(), SocketAddr::from(([127, 0, 0, 1], 9001)));
    let res = call(&frame, "/", Some("lar_session=abc; lar_gate=def; theme=dark")).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(text(res).await, "cookie=theme=dark");
    let res = call(&frame, "/", Some("lar_session=abc; lar_gate=def")).await;
    assert_eq!(text(res).await, "cookie=-");
}

#[tokio::test]
async fn only_laros_may_frame_the_page() {
    let app = spawn_app().await;
    let frame = route(app.port(), SocketAddr::from(([127, 0, 0, 1], 9001)));
    let res = call(&frame, "/", None).await;
    assert!(res.headers().get("x-frame-options").is_none());
    let csp: Vec<&str> = res
        .headers()
        .get_all(header::CONTENT_SECURITY_POLICY)
        .iter()
        .map(|v| v.to_str().unwrap())
        .collect();
    assert_eq!(
        csp,
        [
            "default-src 'self'",
            "frame-ancestors http://lar.local https://lar.local"
        ]
    );
}

#[tokio::test]
async fn redirects_to_the_app_stay_on_the_frame_listener() {
    let app = spawn_app().await;
    let frame = route(app.port(), SocketAddr::from(([127, 0, 0, 1], 9001)));
    let res = call(&frame, "/old", None).await;
    assert_eq!(res.status(), StatusCode::FOUND);
    assert_eq!(res.headers()[header::LOCATION], "/new?a=1");
}

#[tokio::test]
async fn the_check_says_whether_the_app_answers() {
    let app = spawn_app().await;
    let server = SocketAddr::from(([127, 0, 0, 1], 9001));
    let res = call(&route(app.port(), server), FRAME_CHECK_PATH, None).await;
    assert_eq!(res.status(), StatusCode::NO_CONTENT);
    assert_eq!(res.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN], "*");

    let free = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let closed = free.local_addr().unwrap().port();
    drop(free);
    let res = call(&route(closed, server), FRAME_CHECK_PATH, None).await;
    assert_eq!(res.status(), StatusCode::BAD_GATEWAY);
}

#[tokio::test]
async fn a_public_address_never_reaches_an_app() {
    let app = spawn_app().await;
    let frame = route(app.port(), SocketAddr::from(([8, 8, 8, 8], 9001)));
    let res = call(&frame, "/", Some("lar_session=abc")).await;
    assert_eq!(res.status(), StatusCode::BAD_GATEWAY);
}
