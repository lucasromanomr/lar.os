//! Downloads for ready images: LarOS's TLS provider, long bodies, progress.

use std::path::Path;
use std::time::Duration;

use lar_domain::DomainError;
use lar_domain::vms::ProgressFn;
use tokio::io::AsyncWriteExt;

/// A client for GitHub's API and its release downloads (which redirect).
pub(super) fn client() -> Result<reqwest::Client, DomainError> {
    // reqwest is built without a default TLS provider; ring is the one LarOS
    // installs everywhere. Already installed is fine.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .user_agent("LarOS-vms")
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| DomainError::external("vm image client", e))
}

/// Streams `url` into `to`, telling progress in whole percents.
// shortcut: no free-space check first; a full disk fails the write and the job.
pub(super) async fn download(
    http: &reqwest::Client,
    url: &str,
    to: &Path,
    progress: ProgressFn<'_>,
) -> Result<(), DomainError> {
    let failed = |e: &dyn std::fmt::Display| {
        DomainError::unavailable_rule("vm_image_download_failed", format!("download failed: {e}"))
    };
    let mut res = http
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| failed(&e))?;
    let total = res.content_length().filter(|t| *t > 0);
    let mut file = tokio::fs::File::create(to)
        .await
        .map_err(|e| DomainError::external("vm image", e))?;
    let (mut done, mut shown) = (0u64, None);
    progress(None);
    while let Some(chunk) = res.chunk().await.map_err(|e| failed(&e))? {
        file.write_all(&chunk)
            .await
            .map_err(|e| DomainError::external("vm image", e))?;
        done += chunk.len() as u64;
        let percent = total.map(|t| (done.saturating_mul(100) / t).min(100) as u8);
        if percent != shown {
            progress(percent);
            shown = percent;
        }
    }
    file.flush()
        .await
        .map_err(|e| DomainError::external("vm image", e))
}
