//! Reads the framing headers of an app's page by asking it from the server itself.

use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{AppPageProbe, PageHeaders, WebScheme};
use reqwest::header::{CONTENT_SECURITY_POLICY, HeaderMap, HeaderName, X_FRAME_OPTIONS};

/// Asks `127.0.0.1:<port>`, where every app publishes its page. Apps that serve HTTPS
/// use self-signed certificates, so certificates are not checked: only headers are read.
#[derive(Debug, Clone)]
pub struct HttpPageProbe {
    http: reqwest::Client,
}

impl HttpPageProbe {
    pub fn new() -> Result<Self, DomainError> {
        crate::certificates::install_crypto_provider();
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(4))
            .redirect(reqwest::redirect::Policy::limited(5))
            .tls_danger_accept_invalid_certs(true)
            .build()
            .map_err(|e| DomainError::external("http client", e))?;
        Ok(Self { http })
    }
}

/// Every value of `name`, joined with `, `; `None` when the header is absent.
fn joined(headers: &HeaderMap, name: HeaderName) -> Option<String> {
    let values: Vec<&str> = headers
        .get_all(name)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .collect();
    (!values.is_empty()).then(|| values.join(", "))
}

#[async_trait]
impl AppPageProbe for HttpPageProbe {
    async fn headers(&self, scheme: WebScheme, port: u16, path: &str) -> Result<PageHeaders, DomainError> {
        let path = path.trim_start_matches('/');
        let url = format!("{}://127.0.0.1:{port}/{path}", scheme.as_str());
        // The body is never read: dropping the answer closes the connection.
        let res = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|_| DomainError::Unavailable("the app's page did not answer"))?;
        Ok(PageHeaders {
            frame_options: joined(res.headers(), X_FRAME_OPTIONS),
            content_security_policy: joined(res.headers(), CONTENT_SECURITY_POLICY),
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use axum::Router;
    use axum::http::header;
    use axum::routing::get;

    use super::*;

    async fn serve(app: Router) -> u16 {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        port
    }

    #[tokio::test]
    async fn reads_the_framing_headers_after_redirects() {
        let port = serve(
            Router::new()
                .route("/", get(|| async { axum::response::Redirect::to("/admin") }))
                .route(
                    "/admin",
                    get(|| async {
                        (
                            [
                                (header::X_FRAME_OPTIONS, "SAMEORIGIN"),
                                (header::CONTENT_SECURITY_POLICY, "frame-ancestors 'self'"),
                            ],
                            "page",
                        )
                    }),
                )
                .route("/open", get(|| async { "page" })),
        )
        .await;
        let probe = HttpPageProbe::new().unwrap();
        let headers = probe.headers(WebScheme::Http, port, "/").await.unwrap();
        assert_eq!(headers.frame_options.as_deref(), Some("SAMEORIGIN"));
        assert_eq!(
            headers.content_security_policy.as_deref(),
            Some("frame-ancestors 'self'")
        );
        let open = probe.headers(WebScheme::Http, port, "open").await.unwrap();
        assert_eq!(open, PageHeaders::default());
    }

    #[tokio::test]
    async fn a_closed_port_is_unavailable() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let err = HttpPageProbe::new()
            .unwrap()
            .headers(WebScheme::Http, port, "/")
            .await;
        assert!(matches!(err, Err(DomainError::Unavailable(_))));
    }
}
