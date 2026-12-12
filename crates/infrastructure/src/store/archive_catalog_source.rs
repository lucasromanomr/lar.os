use std::io::BufReader;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::store::{CatalogSource, FetchedCatalog, StoreSource};
use reqwest::StatusCode;
use reqwest::header::{ETAG, IF_NONE_MATCH};
use tokio::io::AsyncWriteExt;

use super::archive_catalog;

const WHAT: &str = "app catalog download";

/// Adapter: downloads an app store (`.zip` or `.tar.gz`, Compose, manifest-based or
/// JSON layout) from a source's address, asking with the last ETag so an unchanged store costs one request.
/// The download goes to an unnamed temporary file under `work_dir`, never
/// whole into memory, and is converted on a blocking thread.
#[derive(Debug)]
pub struct ArchiveCatalogSource {
    client: reqwest::Client,
    work_dir: PathBuf,
    max_bytes: u64,
}

impl ArchiveCatalogSource {
    /// Default download limit. The release zip is under 2 MB; a whole branch
    /// download, images included, is about 250 MB.
    pub const MAX_BYTES: u64 = 512 * 1024 * 1024;

    pub fn new(work_dir: impl Into<PathBuf>, max_bytes: u64) -> Result<Self, DomainError> {
        // reqwest is built without a default TLS provider. ring cross-compiles
        // to the Pi with no extra tooling (aws-lc needs cmake); rustls marks it
        // deprecated only for lacking post-quantum key exchange, which a public
        // catalog download does not need. Already installed by an earlier call is fine.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = reqwest::Client::builder()
            .user_agent(concat!("lar/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(20))
            .read_timeout(Duration::from_secs(60))
            .timeout(Duration::from_secs(15 * 60))
            .build()
            .map_err(|e| DomainError::external(WHAT, e))?;
        Ok(Self {
            client,
            work_dir: work_dir.into(),
            max_bytes,
        })
    }

    async fn download(&self, mut res: reqwest::Response) -> Result<std::fs::File, DomainError> {
        let too_big = || DomainError::external(WHAT, format!("larger than {} bytes", self.max_bytes));
        if res.content_length().is_some_and(|n| n > self.max_bytes) {
            return Err(too_big());
        }
        tokio::fs::create_dir_all(&self.work_dir)
            .await
            .map_err(|e| DomainError::external(WHAT, e))?;
        let dir = self.work_dir.clone();
        let file = tokio::task::spawn_blocking(move || tempfile::tempfile_in(dir))
            .await
            .map_err(|e| DomainError::external(WHAT, e))?
            .map_err(|e| DomainError::external(WHAT, e))?;
        let mut out = tokio::fs::File::from_std(file);
        let mut written: u64 = 0;
        while let Some(chunk) = res.chunk().await.map_err(|e| DomainError::external(WHAT, e))? {
            written += chunk.len() as u64;
            if written > self.max_bytes {
                return Err(too_big());
            }
            out.write_all(&chunk)
                .await
                .map_err(|e| DomainError::external(WHAT, e))?;
        }
        out.flush().await.map_err(|e| DomainError::external(WHAT, e))?;
        Ok(out.into_std().await)
    }
}

#[async_trait]
impl CatalogSource for ArchiveCatalogSource {
    async fn fetch(
        &self,
        source: &StoreSource,
        etag: Option<&str>,
    ) -> Result<Option<FetchedCatalog>, DomainError> {
        let mut req = self.client.get(source.url.as_str());
        if let Some(etag) = etag {
            req = req.header(IF_NONE_MATCH, etag);
        }
        let res = req.send().await.map_err(|e| DomainError::external(WHAT, e))?;
        if res.status() == StatusCode::NOT_MODIFIED {
            return Ok(None);
        }
        if !res.status().is_success() {
            return Err(DomainError::external(
                WHAT,
                format!("server answered {}", res.status()),
            ));
        }
        let new_etag = res
            .headers()
            .get(ETAG)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let file = self.download(res).await?;
        let fetched_at = SystemTime::now();
        let store_id = source.id.to_string();
        let url = source.url.as_str().to_owned();
        let fetched = tokio::task::spawn_blocking(move || {
            archive_catalog::read_catalog(BufReader::new(file), &store_id, &url, new_etag, fetched_at)
        })
        .await
        .map_err(|e| DomainError::external(WHAT, e))??;
        tracing::info!(
            source = %source.id,
            layout = fetched.kind.as_str(),
            apps = fetched.catalog.apps().len(),
            "app catalog downloaded"
        );
        Ok(Some(fetched))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::Router;
    use axum::http::{HeaderMap, StatusCode as Status};
    use axum::response::IntoResponse;
    use axum::routing::get;

    use super::super::casaos_archive::tests::sample_files;
    use super::super::store_archive::tests::zip_of;
    use super::*;

    /// Serves the sample store at `/store.zip` with ETag `"v1"`, a 500 at
    /// `/broken` and a non-archive at `/html`. Returns the base URL and a hit counter.
    async fn serve() -> (String, Arc<AtomicUsize>) {
        let zip = zip_of(&sample_files("CasaOS-AppStore-main/"));
        let hits = Arc::new(AtomicUsize::new(0));
        let counter = hits.clone();
        let app = Router::new()
            .route(
                "/store.zip",
                get(move |headers: HeaderMap| {
                    let zip = zip.clone();
                    counter.fetch_add(1, Ordering::SeqCst);
                    async move {
                        if headers.get("if-none-match").is_some_and(|v| v == "\"v1\"") {
                            return Status::NOT_MODIFIED.into_response();
                        }
                        ([("etag", "\"v1\"")], zip).into_response()
                    }
                }),
            )
            .route("/broken", get(|| async { Status::INTERNAL_SERVER_ERROR }))
            .route("/html", get(|| async { "<html>sign in</html>" }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await });
        (format!("http://{addr}"), hits)
    }

    /// The adapter with one source to ask.
    struct Under {
        adapter: ArchiveCatalogSource,
        store: StoreSource,
    }

    impl Under {
        async fn fetch(&self, etag: Option<&str>) -> Result<Option<lar_domain::store::Catalog>, DomainError> {
            Ok(self.adapter.fetch(&self.store, etag).await?.map(|f| f.catalog))
        }
    }

    fn source(url: String, dir: &tempfile::TempDir, max: u64) -> Under {
        use lar_domain::store::{SourceId, SourceKind, SourceUrl};
        Under {
            adapter: ArchiveCatalogSource::new(dir.path().join("store"), max).unwrap(),
            store: StoreSource {
                id: SourceId::parse("casaos").unwrap(),
                name: "CasaOS".into(),
                url: SourceUrl::parse(&url).unwrap(),
                kind: SourceKind::Casaos,
                enabled: true,
                builtin: true,
            },
        }
    }

    #[tokio::test]
    async fn downloads_then_skips_when_unchanged() {
        let (base, hits) = serve().await;
        let dir = tempfile::tempdir().unwrap();
        let s = source(format!("{base}/store.zip"), &dir, ArchiveCatalogSource::MAX_BYTES);
        let catalog = s.fetch(None).await.unwrap().unwrap();
        assert_eq!(catalog.apps().len(), 4);
        assert_eq!(catalog.source_etag(), Some("\"v1\""));
        assert_eq!(catalog.apps()[0].store_id, "casaos");
        assert!(s.fetch(Some("\"v1\"")).await.unwrap().is_none());
        assert!(s.fetch(Some("\"old\"")).await.unwrap().is_some());
        assert_eq!(hits.load(Ordering::SeqCst), 3);
        // The temporary download leaves nothing behind.
        assert_eq!(std::fs::read_dir(dir.path().join("store")).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn refuses_oversized_downloads() {
        let (base, _) = serve().await;
        let dir = tempfile::tempdir().unwrap();
        let err = source(format!("{base}/store.zip"), &dir, 100)
            .fetch(None)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("larger than 100 bytes"), "{err}");
    }

    #[tokio::test]
    async fn reports_server_and_format_errors() {
        let (base, _) = serve().await;
        let dir = tempfile::tempdir().unwrap();
        for path in ["/broken", "/html", "/missing"] {
            let err = source(format!("{base}{path}"), &dir, 1024)
                .fetch(None)
                .await
                .unwrap_err();
            assert!(matches!(err, DomainError::External { .. }), "{path}: {err}");
        }
        let unreachable = source("http://127.0.0.1:1/store.zip".into(), &dir, 1024);
        assert!(unreachable.fetch(None).await.is_err());
    }

    /// Downloads the real store once:
    /// `LAR_STORE_URL=https://... cargo test -p lar-infrastructure real_download -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "needs network"]
    async fn real_download() {
        let url = std::env::var("LAR_STORE_URL").expect("set LAR_STORE_URL");
        let dir = tempfile::tempdir().unwrap();
        let started = std::time::Instant::now();
        let s = source(url, &dir, ArchiveCatalogSource::MAX_BYTES);
        let catalog = s.fetch(None).await.unwrap().unwrap();
        println!(
            "apps: {}, etag: {:?}, took {:?}",
            catalog.apps().len(),
            catalog.source_etag(),
            started.elapsed()
        );
        let again = s.fetch(catalog.source_etag()).await.unwrap();
        println!("unchanged on second fetch: {}", again.is_none());
    }
}
