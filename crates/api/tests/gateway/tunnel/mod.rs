//! Tunnel resolution and browser app entry through the real gateway router.

mod cache;
mod custom_names;
mod exchange;
mod fixture;
mod origin;
mod public_hosts;
mod removed_publications;
mod resolution;
mod store;

use super::*;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use fixture::Fixture;
use lar_domain::auth::{Role, SessionDigest};
use lar_domain::gateway::GateSessionStore;
use std::sync::atomic::Ordering;
use store::{Apps, Publications, Sessions, Settings, TestClock};

const LAR: &str = "lar.example.com";
const APP: &str = "notes-lar.example.com";
const MUSIC: &str = "music-lar.example.com";
const ENTRY: &str = "/api/v1/auth/app-entry";

fn host(name: &str) -> Hostname {
    Hostname::parse(name).unwrap()
}

fn visit(method: &str, host: &str, path: &str) -> axum::http::request::Builder {
    req(method, host, path)
        .header("cf-connecting-ip", "203.0.113.15")
        .header("x-forwarded-proto", "https")
        .header(header::ACCEPT, "text/html")
}

fn location(res: &axum::response::Response) -> &str {
    res.headers().get(header::LOCATION).unwrap().to_str().unwrap()
}

fn cookies(res: &axum::response::Response) -> Vec<&str> {
    res.headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|v| v.to_str().unwrap())
        .collect()
}

fn assert_private(res: &axum::response::Response) {
    assert_eq!(res.headers()[header::CACHE_CONTROL], "no-store");
    assert_eq!(res.headers()[header::REFERRER_POLICY], "no-referrer");
}

fn request_cookies(res: &axum::response::Response) -> String {
    cookies(res)
        .iter()
        .map(|v| v.split(';').next().unwrap())
        .collect::<Vec<_>>()
        .join("; ")
}

fn after_host<'a>(location: &'a str, host: &str) -> &'a str {
    location
        .strip_prefix(&format!("https://{host}"))
        .filter(|path| path.starts_with('/'))
        .unwrap()
}

struct Start {
    state: String,
    entry: String,
}

async fn start(f: &Fixture, host: &str, next: &str, reuse: Option<&str>) -> Start {
    let mut request = visit("GET", host, next);
    if let Some(cookie) = reuse {
        request = request.header(header::COOKIE, cookie);
    }
    let res = f.request(request).await;
    assert_eq!(res.status(), StatusCode::FOUND);
    assert_private(&res);
    assert!(cookies(&res).iter().any(|c| {
        c.starts_with("lar_gate_state=")
            && c.contains("HttpOnly")
            && c.contains("Secure")
            && c.contains("SameSite=Lax")
            && c.contains("Path=/.lar/")
    }));
    Start {
        state: request_cookies(&res),
        entry: after_host(location(&res), LAR).to_owned(),
    }
}

async fn issue(f: &Fixture, host: &str, start: &Start, parent: &str) -> String {
    let res = f
        .request(visit("GET", LAR, &start.entry).header(header::COOKIE, parent))
        .await;
    assert_eq!(res.status(), StatusCode::FOUND);
    assert_private(&res);
    let enter = after_host(location(&res), host);
    assert!(enter.starts_with("/.lar/enter?ticket="));
    enter.to_owned()
}

async fn accept(f: &Fixture, host: &str, enter: &str, state: &str) -> axum::response::Response {
    f.request(visit("GET", host, enter).header(header::COOKIE, state))
        .await
}

async fn app_cookie(f: &Fixture, app: &str, parent: &str) -> String {
    let start = start(f, app, "/web", None).await;
    let enter = issue(f, app, &start, parent).await;
    let res = accept(f, app, &enter, &start.state).await;
    assert_eq!(res.status(), StatusCode::FOUND);
    cookies(&res)
        .iter()
        .find(|v| v.starts_with("lar_gate="))
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned()
}
