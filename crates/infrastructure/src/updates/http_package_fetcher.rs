//! Adapter: downloads a release package to disk and checks its SHA-256.

mod delta;
#[cfg(test)]
mod integration;

use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::updates::{PackageFetcher, PackageRef, Progress, UpdateError, parse_checksum};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use super::http::{client, read_limited};

/// Largest package accepted; a LarOS release is a few tens of MB.
pub const MAX_PACKAGE_BYTES: u64 = 512 * 1024 * 1024;
/// Largest checksum file read: one line is enough.
const MAX_CHECKSUM_BYTES: usize = 1024;

/// Streams packages into a folder (`<LAR_DATA_DIR>/updates`), hashing on the way.
#[derive(Debug, Clone)]
pub struct HttpPackageFetcher {
    client: reqwest::Client,
    dir: PathBuf,
    max_bytes: u64,
    prefix: PathBuf,
}

impl HttpPackageFetcher {
    pub fn new(dir: impl Into<PathBuf>) -> Result<Self, DomainError> {
        Self::with_limit(dir, MAX_PACKAGE_BYTES)
    }

    /// Another size limit, for tests.
    pub fn with_limit(dir: impl Into<PathBuf>, max_bytes: u64) -> Result<Self, DomainError> {
        Ok(Self {
            client: client(Duration::from_secs(30 * 60))?,
            dir: dir.into(),
            max_bytes,
            prefix: PathBuf::from("/opt/lar"),
        })
    }

    async fn get(&self, url: &str) -> Result<reqwest::Response, DomainError> {
        let res = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|e| UpdateError::download_failed(e.without_url()))?;
        if !res.status().is_success() {
            return Err(UpdateError::download_failed(format!(
                "the server answered {}",
                res.status()
            )));
        }
        Ok(res)
    }

    /// Writes the body to `to`, returning its SHA-256 as lowercase hex.
    async fn save(
        &self,
        mut res: reqwest::Response,
        to: &Path,
        progress: &mut dyn Progress,
    ) -> Result<String, DomainError> {
        let too_big = || UpdateError::download_failed(format!("larger than {} bytes", self.max_bytes));
        let total = res.content_length();
        if total.is_some_and(|n| n > self.max_bytes) {
            return Err(too_big());
        }
        let io = |e: std::io::Error| DomainError::external("update download", e);
        let mut out = tokio::fs::File::create(to).await.map_err(io)?;
        let mut hash = Sha256::new();
        let mut written: u64 = 0;
        let mut percent = 0;
        while let Some(chunk) = res
            .chunk()
            .await
            .map_err(|e| UpdateError::download_failed(e.without_url()))?
        {
            written += chunk.len() as u64;
            if written > self.max_bytes {
                return Err(too_big());
            }
            hash.update(&chunk);
            out.write_all(&chunk).await.map_err(io)?;
            if let Some(total) = total.filter(|t| *t > 0) {
                let share = (written * 100 / total).min(99) as u8;
                if share > percent {
                    progress.downloaded(share).await?;
                    percent = share;
                }
            }
        }
        out.sync_all().await.map_err(io)?;
        Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }
}

#[async_trait]
impl PackageFetcher for HttpPackageFetcher {
    async fn fetch(&self, package: &PackageRef, progress: &mut dyn Progress) -> Result<PathBuf, DomainError> {
        let checksum = self.get(&package.checksum_url).await?;
        let checksum = read_limited(checksum, MAX_CHECKSUM_BYTES)
            .await
            .map_err(UpdateError::download_failed)?;
        let expected = parse_checksum(&String::from_utf8_lossy(&checksum), &package.file_name)?;

        tokio::fs::create_dir_all(&self.dir)
            .await
            .map_err(|e| DomainError::external("update download", e))?;
        let part = self.dir.join(format!("{}.part", package.file_name));
        let done = self.dir.join(&package.file_name);
        if let Some(patch) = &package.delta {
            match self.try_delta(patch, &expected, progress).await {
                Ok(rebuilt) => {
                    progress.verifying().await?;
                    tokio::fs::rename(rebuilt.path().join("release.gz"), &done)
                        .await
                        .map_err(|e| DomainError::external("update download", e))?;
                    tracing::info!("verified differential update");
                    return Ok(done);
                }
                Err(_) => {
                    tracing::info!("delta unavailable or incompatible, downloading full package");
                    progress.downloaded(0).await?;
                }
            }
        }
        let res = self.get(&package.archive_url).await?;
        let actual = match self.save(res, &part, progress).await {
            Ok(hex) => hex,
            Err(e) => {
                let _ = tokio::fs::remove_file(&part).await;
                return Err(e);
            }
        };
        if let Err(e) = progress.verifying().await {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(e);
        }
        if actual != expected {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(UpdateError::checksum_mismatch());
        }
        tokio::fs::rename(&part, &done)
            .await
            .map_err(|e| DomainError::external("update download", e))?;
        Ok(done)
    }
}

#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::routing::get;
    use lar_domain::updates::Version;

    use super::*;

    #[derive(Default)]
    pub(super) struct Recorded {
        percent: u8,
        verifying: bool,
    }

    #[async_trait]
    impl Progress for Recorded {
        async fn downloaded(&mut self, percent: u8) -> Result<(), DomainError> {
            self.percent = percent;
            Ok(())
        }

        async fn verifying(&mut self) -> Result<(), DomainError> {
            self.verifying = true;
            Ok(())
        }
    }

    const BODY: &[u8] = b"pretend this is a gzip archive";
    const NAME: &str = "lar-0.2.0-aarch64.tar.gz";

    fn sha(bytes: &[u8]) -> String {
        Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Serves the package and a checksum file whose line is `line`.
    async fn serve(line: String) -> String {
        let app = Router::new()
            .route("/pkg", get(|| async { BODY }))
            .route("/sum", get(move || async move { line }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await });
        format!("http://{addr}")
    }

    fn package(base: &str) -> PackageRef {
        PackageRef {
            delta: None,
            version: Version::parse("0.2.0").unwrap(),
            file_name: NAME.into(),
            top_dir: "lar-0.2.0-aarch64".into(),
            archive_url: format!("{base}/pkg"),
            checksum_url: format!("{base}/sum"),
        }
    }

    #[tokio::test]
    async fn downloads_and_verifies() {
        let base = serve(format!("{}  {NAME}\n", sha(BODY))).await;
        let dir = tempfile::tempdir().unwrap();
        let mut progress = Recorded::default();
        let fetcher = HttpPackageFetcher::new(dir.path().join("updates")).unwrap();
        let path = fetcher.fetch(&package(&base), &mut progress).await.unwrap();
        assert_eq!(path, dir.path().join("updates").join(NAME));
        assert_eq!(std::fs::read(&path).unwrap(), BODY);
        assert_eq!(progress.percent, 99);
        assert!(progress.verifying);
    }

    #[tokio::test]
    async fn a_wrong_hash_keeps_nothing() {
        let base = serve(format!("{}  {NAME}\n", sha(b"something else"))).await;
        let dir = tempfile::tempdir().unwrap();
        let fetcher = HttpPackageFetcher::new(dir.path()).unwrap();
        let err = fetcher
            .fetch(&package(&base), &mut Recorded::default())
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("update_checksum_mismatch"));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn too_large_or_unreachable_is_a_download_failure() {
        let base = serve(format!("{}  {NAME}\n", sha(BODY))).await;
        let dir = tempfile::tempdir().unwrap();
        let small = HttpPackageFetcher::with_limit(dir.path(), 4).unwrap();
        let err = small
            .fetch(&package(&base), &mut Recorded::default())
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("update_download_failed"));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);

        let gone = HttpPackageFetcher::new(dir.path()).unwrap();
        let err = gone
            .fetch(&package("http://127.0.0.1:1"), &mut Recorded::default())
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("update_download_failed"));
    }

    #[tokio::test]
    async fn a_checksum_for_another_file_is_invalid() {
        let base = serve(format!("{}  other.tar.gz\n", sha(BODY))).await;
        let dir = tempfile::tempdir().unwrap();
        let err = HttpPackageFetcher::new(dir.path())
            .unwrap()
            .fetch(&package(&base), &mut Recorded::default())
            .await
            .unwrap_err();
        assert_eq!(err.code(), Some("update_package_invalid"));
    }
}
