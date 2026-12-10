//! The HTTP client the updates adapters share.

use std::time::Duration;

use lar_domain::DomainError;

/// Sent with every request; GitHub's API refuses requests without one.
pub(super) const USER_AGENT: &str = "LarOS-updater";

/// A client with LarOS's TLS provider and timeouts. `total` bounds a whole
/// request, body included.
pub(super) fn client(total: Duration) -> Result<reqwest::Client, DomainError> {
    // reqwest is built without a default TLS provider; ring is the one LarOS
    // installs everywhere (see the store catalog source). Already installed is fine.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .timeout(total)
        .build()
        .map_err(|e| DomainError::external("update client", e))
}

/// Reads at most `max` bytes of `res`'s body; more is an error.
pub(super) async fn read_limited(mut res: reqwest::Response, max: usize) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|e| e.to_string())? {
        if body.len() + chunk.len() > max {
            return Err(format!("answer larger than {max} bytes"));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}
