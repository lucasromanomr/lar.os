//! Fetches link icons over HTTP: the page's declared icon or `/favicon.ico`, or a chosen picture.

use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::links::{IconFetcher, IconImage, LinkUrl};
use reqwest::Url;

use super::page_icons::best_icon_href;

/// The most of a page read while looking for its icon.
const PAGE_LIMIT: usize = 512 * 1024;
const TIMEOUT: Duration = Duration::from_secs(6);

/// Icons fetched with a short timeout and size limits. Links usually point at devices on the
/// home network with self-signed certificates, so certificates are not checked: the worst a
/// spoofed answer can do is show the wrong picture, which is only ever sent as an image.
#[derive(Debug, Clone)]
pub struct HttpIconFetcher {
    http: reqwest::Client,
}

impl HttpIconFetcher {
    pub fn new() -> Result<Self, DomainError> {
        crate::certificates::install_crypto_provider();
        let http = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .connect_timeout(Duration::from_secs(3))
            .redirect(reqwest::redirect::Policy::limited(4))
            .tls_danger_accept_invalid_certs(true)
            .user_agent("Mozilla/5.0 (LarOS link icons)")
            .build()
            .map_err(|e| DomainError::external("http client", e))?;
        Ok(Self { http })
    }

    /// GETs `url` and reads at most `limit` bytes; returns the final address (after redirects).
    async fn get(&self, url: Url, limit: usize) -> Result<(Url, Vec<u8>), DomainError> {
        let mut res = self.http.get(url).send().await.map_err(unreachable)?;
        if !res.status().is_success() {
            return Err(DomainError::NotFound(format!("icon answered {}", res.status())));
        }
        let at = res.url().clone();
        let mut body = Vec::new();
        while let Some(chunk) = res.chunk().await.map_err(unreachable)? {
            if body.len() + chunk.len() > limit {
                return Err(DomainError::NotFound("icon is too large".into()));
            }
            body.extend_from_slice(&chunk);
        }
        Ok((at, body))
    }

    async fn picture(&self, url: Url) -> Result<IconImage, DomainError> {
        // One byte more than allowed, so a too-large picture is told apart from a full one.
        let (_, bytes) = self.get(url, IconImage::MAX_BYTES + 1).await?;
        IconImage::from_bytes(bytes).ok_or_else(|| DomainError::NotFound("not a picture we accept".into()))
    }
}

fn unreachable(_: reqwest::Error) -> DomainError {
    DomainError::Unavailable("the site could not be reached")
}

fn parse(url: &LinkUrl) -> Result<Url, DomainError> {
    Url::parse(url.as_str()).map_err(|e| DomainError::Invalid(format!("bad address: {e}")))
}

/// Only web addresses: a page must not point the server at `file:` or another scheme.
fn web(url: Url) -> Option<Url> {
    matches!(url.scheme(), "http" | "https").then_some(url)
}

#[async_trait]
impl IconFetcher for HttpIconFetcher {
    async fn site_icon(&self, page: &LinkUrl) -> Result<IconImage, DomainError> {
        let page = parse(page)?;
        let fallback = page
            .join("/favicon.ico")
            .map_err(|e| DomainError::Invalid(e.to_string()))?;
        let declared = match self.get(page, PAGE_LIMIT).await {
            Ok((at, html)) => best_icon_href(&String::from_utf8_lossy(&html))
                .and_then(|href| at.join(&href).ok())
                .and_then(web),
            Err(DomainError::NotFound(_)) => None,
            Err(e) => return Err(e),
        };
        if let Some(url) = declared
            && let Ok(icon) = self.picture(url).await
        {
            return Ok(icon);
        }
        self.picture(fallback).await
    }

    async fn image(&self, url: &LinkUrl) -> Result<IconImage, DomainError> {
        self.picture(parse(url)?).await
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use axum::Router;
    use axum::http::header;
    use axum::response::IntoResponse;
    use axum::routing::get;

    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nfake";

    async fn serve(app: Router) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        format!("http://{addr}")
    }

    fn url(s: &str) -> LinkUrl {
        LinkUrl::parse(s).unwrap()
    }

    #[tokio::test]
    async fn finds_the_declared_icon_then_falls_back_to_favicon_ico() {
        let base = serve(
            Router::new()
                .route(
                    "/",
                    get(|| async { r#"<link rel="icon" sizes="32x32" href="img/icon.png">"# }),
                )
                .route(
                    "/img/icon.png",
                    get(|| async { ([(header::CONTENT_TYPE, "text/plain")], PNG).into_response() }),
                )
                .route("/plain", get(|| async { "<html>no icon</html>" }))
                .route(
                    "/favicon.ico",
                    get(|| async { b"\x00\x00\x01\x00ico".as_slice() }),
                ),
        )
        .await;
        let fetch = HttpIconFetcher::new().unwrap();
        let icon = fetch.site_icon(&url(&format!("{base}/"))).await.unwrap();
        assert_eq!(icon.bytes, PNG, "the type comes from the bytes, not the header");
        let fallback = fetch.site_icon(&url(&format!("{base}/plain"))).await.unwrap();
        assert_eq!(fallback.kind.mime(), "image/x-icon");
    }

    #[tokio::test]
    async fn refuses_what_is_not_a_picture() {
        let base = serve(Router::new().route("/page.html", get(|| async { "<html></html>" }))).await;
        let fetch = HttpIconFetcher::new().unwrap();
        let err = fetch.image(&url(&format!("{base}/page.html"))).await.unwrap_err();
        assert!(matches!(err, DomainError::NotFound(_)), "{err:?}");
        let missing = fetch
            .site_icon(&url(&format!("{base}/nothing")))
            .await
            .unwrap_err();
        assert!(matches!(missing, DomainError::NotFound(_)), "{missing:?}");
    }
}
