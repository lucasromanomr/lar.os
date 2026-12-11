//! Refuses changes sent by pages LarOS did not serve.
//!
//! `SameSite=Strict` keeps the session cookie away from other sites, but a page on
//! another port of the same host (any app opened on its own port) or on an app's
//! gateway subdomain is the same site, so the browser still attaches the cookie. A
//! form, or a `fetch` with `mode: "no-cors"`, needs no CORS preflight for a POST
//! without a body or with a `text/plain` one (a file upload, a restart, an app stop).
//! Browsers always send `Origin` on such requests, so any change whose `Origin` is not
//! LarOS's own host and port is refused. Clients that are not browsers send no
//! `Origin` and cannot ride on someone else's cookie, so they pass.

use axum::extract::Request;
use axum::http::Method;
use axum::middleware::Next;
use axum::response::Response;
use lar_domain::DomainError;

use crate::error::ApiError;
use crate::terminal::same_origin;

/// Middleware: reads pass; any other method must come from LarOS's own origin.
pub async fn refuse_cross_site(req: Request, next: Next) -> Result<Response, ApiError> {
    if !reads(req.method()) && !same_origin::allowed(req.headers()) {
        return Err(DomainError::Forbidden.into());
    }
    Ok(next.run(req).await)
}

fn reads(method: &Method) -> bool {
    matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use axum::routing::post;
    use axum::{Router, middleware};
    use tower::ServiceExt;

    use super::*;

    fn app() -> Router {
        Router::new()
            .route(
                "/api/v1/system/restart",
                post(|| async { "ok" }).get(|| async { "ok" }),
            )
            .layer(middleware::from_fn(refuse_cross_site))
    }

    async fn send(method: &str, origin: Option<&str>) -> StatusCode {
        let mut req = Request::builder()
            .method(method)
            .uri("/api/v1/system/restart")
            .header("host", "lar.local");
        if let Some(origin) = origin {
            req = req.header("origin", origin);
        }
        app()
            .oneshot(req.body(Body::empty()).unwrap())
            .await
            .unwrap()
            .status()
    }

    #[tokio::test]
    async fn changes_from_another_port_or_host_are_refused() {
        assert_eq!(
            send("POST", Some("http://lar.local:8080")).await,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            send("POST", Some("https://app.lar.local")).await,
            StatusCode::FORBIDDEN
        );
        assert_eq!(send("POST", Some("null")).await, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn own_pages_reads_and_non_browsers_pass() {
        assert_eq!(send("POST", Some("http://lar.local")).await, StatusCode::OK);
        assert_eq!(send("POST", None).await, StatusCode::OK);
        assert_eq!(send("GET", Some("http://lar.local:8080")).await, StatusCode::OK);
    }
}
