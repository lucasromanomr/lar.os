//! Downloads a small text file from a public `https` host, safely.
//!
//! Lar runs as root inside the home network, so a link typed by a user must
//! not reach the router, the NAS or Lar itself (SSRF). Every host is resolved
//! here, every address must be public, and the connection is pinned to those
//! addresses so a second DNS answer cannot point it elsewhere. Redirects are
//! followed by hand, a few at most, each one checked the same way.

use std::net::SocketAddr;
use std::time::Duration;

use lar_domain::DomainError;
use lar_domain::apps::is_public_ip;
use reqwest::Url;
use reqwest::redirect::Policy;

/// Limits for one download.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Limits {
    /// Largest body accepted.
    pub max_bytes: usize,
    /// Time for the whole download, redirects included.
    pub timeout: Duration,
    /// Redirects followed before giving up.
    pub max_redirects: u8,
}

/// The body of `url` as text, within `limits`.
pub(crate) async fn fetch_text(url: &str, limits: Limits) -> Result<String, DomainError> {
    use_ring_provider();
    tokio::time::timeout(limits.timeout, follow(url, limits))
        .await
        .map_err(|_| DomainError::Unavailable("the download took too long"))?
}

async fn follow(url: &str, limits: Limits) -> Result<String, DomainError> {
    let mut url = parse(url)?;
    for _ in 0..=limits.max_redirects {
        let (host, addrs) = public_addrs(&url).await?;
        let client = reqwest::Client::builder()
            .user_agent(concat!("lar/", env!("CARGO_PKG_VERSION")))
            .redirect(Policy::none())
            .no_proxy()
            .resolve_to_addrs(&host, &addrs)
            .build()
            .map_err(|e| DomainError::external("compose download", e))?;
        let res = client.get(url.clone()).send().await.map_err(unreachable)?;
        if res.status().is_redirection() {
            let next = res
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok());
            let next = next.ok_or(DomainError::Unavailable("a redirect has no target"))?;
            url = parse(
                url.join(next)
                    .map_err(|_| invalid("compose_url_redirect_invalid", "a redirect target is not a link"))?
                    .as_str(),
            )?;
            continue;
        }
        if !res.status().is_success() {
            tracing::debug!(status = %res.status(), "compose download refused");
            return Err(DomainError::Unavailable("the server did not send the file"));
        }
        return read_limited(res, limits.max_bytes).await;
    }
    Err(invalid(
        "compose_url_too_many_redirects",
        "the link redirects too many times",
    ))
}

/// An `https` link with a host and no credentials.
fn parse(raw: &str) -> Result<Url, DomainError> {
    let url = Url::parse(raw).map_err(|_| invalid("compose_url_invalid", "the link is not valid"))?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(invalid("compose_url_not_https", "only https links are allowed"));
    }
    Ok(url)
}

/// The host and its addresses, refusing hosts with any non-public address.
async fn public_addrs(url: &Url) -> Result<(String, Vec<SocketAddr>), DomainError> {
    let host = url
        .host_str()
        .unwrap_or_default()
        .trim_matches(['[', ']'])
        .to_owned();
    let port = url.port_or_known_default().unwrap_or(443);
    let addrs: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), port))
        .await
        .map_err(|_| DomainError::Unavailable("the link's host could not be found"))?
        .collect();
    if addrs.is_empty() || addrs.iter().any(|a| !is_public_ip(a.ip())) {
        return Err(invalid(
            "compose_url_private",
            "links to this network or to private addresses are not allowed",
        ));
    }
    Ok((host, addrs))
}

/// The body as UTF-8, stopping as soon as it is larger than `max_bytes`.
pub(crate) async fn read_limited(
    mut res: reqwest::Response,
    max_bytes: usize,
) -> Result<String, DomainError> {
    let too_big = || {
        invalid(
            "compose_file_too_large",
            "the file is too large for a compose file",
        )
    };
    if res.content_length().is_some_and(|n| n > max_bytes as u64) {
        return Err(too_big());
    }
    let mut body = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(unreachable)? {
        if body.len() + chunk.len() > max_bytes {
            return Err(too_big());
        }
        body.extend_from_slice(&chunk);
    }
    String::from_utf8(body).map_err(|_| invalid("compose_file_not_text", "the file is not text"))
}

/// reqwest is built without a TLS provider; Lar uses ring everywhere (it
/// cross-compiles to the Pi without cmake). Installing it twice is harmless.
fn use_ring_provider() {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
}

fn invalid(code: &'static str, message: &str) -> DomainError {
    DomainError::invalid(code, message)
}

fn unreachable(e: reqwest::Error) -> DomainError {
    tracing::debug!(error = %e, "compose download failed");
    DomainError::Unavailable("the file could not be downloaded")
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    const LIMITS: Limits = Limits {
        max_bytes: 64,
        timeout: Duration::from_secs(5),
        max_redirects: 3,
    };

    #[tokio::test]
    async fn refuses_other_schemes_and_private_hosts() {
        for url in [
            "http://example.com/c.yml",
            "https://user@example.com/c.yml",
            "file:///etc/passwd",
            "https://127.0.0.1/c.yml",
            "https://localhost/c.yml",
            "https://[::1]/c.yml",
            "https://169.254.169.254/latest",
            "https://192.168.1.1:8443/c.yml",
            "https://0x7f000001/c.yml",
        ] {
            let err = fetch_text(url, LIMITS).await.unwrap_err();
            assert!(matches!(err, DomainError::Rule { .. }), "{url}: {err:?}");
        }
    }

    /// A one-shot HTTP server on loopback answering `body`.
    async fn serve(body: &'static [u8]) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = [0; 1024];
            let _ = socket.read(&mut buf).await;
            let head = "HTTP/1.1 200 OK\r\nconnection: close\r\n\r\n";
            let _ = socket.write_all(head.as_bytes()).await;
            let _ = socket.write_all(body).await;
        });
        format!("http://{addr}/")
    }

    #[tokio::test]
    async fn reads_small_text_and_stops_large_or_binary_bodies() {
        use_ring_provider();
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let res = client.get(serve(b"services: {}\n").await).send().await.unwrap();
        assert_eq!(read_limited(res, 64).await.unwrap(), "services: {}\n");
        let res = client.get(serve(&[b'x'; 200]).await).send().await.unwrap();
        let err = read_limited(res, 64).await.unwrap_err();
        assert_eq!(err.code(), Some("compose_file_too_large"));
        let res = client.get(serve(&[0xff, 0xfe]).await).send().await.unwrap();
        let err = read_limited(res, 64).await.unwrap_err();
        assert_eq!(err.code(), Some("compose_file_not_text"));
    }
}
