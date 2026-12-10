use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use flate2::read::GzDecoder;
use lar_domain::DomainError;
use lar_domain::store::{Catalog, CatalogSource, Category};
use tokio::process::Command;

use super::casaos_compose::{parse_app, parse_categories};

/// Biggest archive we download; the real one is a few hundred MB of pictures.
const MAX_DOWNLOAD_BYTES: u64 = 1 << 30;
/// Biggest archive content we decompress, against archives built to blow up.
const MAX_UNPACKED_BYTES: u64 = 4 << 30;
/// Biggest single file we read out of the archive.
const MAX_FILE_BYTES: u64 = 1 << 20;
/// Longest a whole download may take.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30 * 60);

/// Downloads a CasaOS-format store as a `.tar.gz` of its repository (GitHub's
/// branch archive) and reads `Apps/<Name>/docker-compose.yml` and
/// `category-list.json` from it. Only `https://` is fetched, with `curl`
/// (it follows the system's proxy and certificate settings); a `file://` URL
/// reads a local archive.
#[derive(Debug, Clone)]
pub struct CasaosArchiveSource {
    url: String,
    /// Where the archive is kept while it is read; removed after.
    work_dir: PathBuf,
    curl: PathBuf,
}

impl CasaosArchiveSource {
    pub fn new(url: impl Into<String>, work_dir: impl Into<PathBuf>) -> Result<Self, DomainError> {
        let url = url.into();
        if !(url.starts_with("https://") || url.starts_with("file://")) {
            return Err(DomainError::Invalid(format!(
                "the store address must start with https:// or file://, got \"{url}\""
            )));
        }
        Ok(Self {
            url,
            work_dir: work_dir.into(),
            curl: PathBuf::from("curl"),
        })
    }

    /// Uses another `curl` binary (tests point this at a stand-in script).
    pub fn with_curl(mut self, curl: impl Into<PathBuf>) -> Self {
        self.curl = curl.into();
        self
    }

    async fn download(&self) -> Result<tempfile::TempPath, DomainError> {
        let cache = |e: std::io::Error| DomainError::external("store cache", e);
        tokio::fs::create_dir_all(&self.work_dir).await.map_err(cache)?;
        let temp = tempfile::NamedTempFile::new_in(&self.work_dir)
            .map_err(cache)?
            .into_temp_path();
        let mut cmd = Command::new(&self.curl);
        cmd.args(["--fail", "--silent", "--show-error", "--location"])
            .args(["--proto", "=https", "--proto-redir", "=https"])
            .args(["--max-filesize", &MAX_DOWNLOAD_BYTES.to_string()])
            .args([
                "--connect-timeout",
                "30",
                "--speed-limit",
                "1024",
                "--speed-time",
                "60",
            ])
            .arg("--output")
            .arg(&temp)
            .arg(&self.url)
            .stdin(Stdio::null())
            .kill_on_drop(true);
        let output = match tokio::time::timeout(DOWNLOAD_TIMEOUT, cmd.output()).await {
            Err(_) => {
                return Err(DomainError::external(
                    "store download",
                    "took too long and was stopped",
                ));
            }
            Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(DomainError::Unavailable("curl"));
            }
            Ok(Err(e)) => return Err(DomainError::external("store download", e)),
            Ok(Ok(output)) => output,
        };
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(DomainError::external("store download", stderr.trim()));
        }
        Ok(temp)
    }
}

#[async_trait]
impl CatalogSource for CasaosArchiveSource {
    async fn fetch(&self) -> Result<Catalog, DomainError> {
        let read = |path: PathBuf| tokio::task::spawn_blocking(move || read_archive(&path));
        let mut catalog = if let Some(path) = self.url.strip_prefix("file://") {
            read(PathBuf::from(path)).await
        } else {
            let temp = self.download().await?;
            let catalog = read(temp.to_path_buf()).await;
            drop(temp);
            catalog
        }
        .map_err(|e| DomainError::external("store archive", e))??;
        catalog.refreshed_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|d| i64::try_from(d.as_secs()).ok());
        tracing::info!(apps = catalog.apps.len(), "store catalog downloaded");
        Ok(catalog)
    }
}

/// Reads the catalog out of a `.tar.gz` whose files sit under one top folder
/// (`CasaOS-AppStore-main/...`). Blocking: run it off the async threads.
pub(crate) fn read_archive(path: &Path) -> Result<Catalog, DomainError> {
    let fail = |e: std::io::Error| DomainError::external("store archive", e);
    let file = std::fs::File::open(path).map_err(fail)?;
    let mut archive = tar::Archive::new(GzDecoder::new(file).take(MAX_UNPACKED_BYTES));
    let mut composes: Vec<(String, String)> = Vec::new();
    let mut categories: Vec<Category> = Vec::new();

    for entry in archive.entries().map_err(fail)? {
        let entry = entry.map_err(fail)?;
        let path = entry.path().map_err(fail)?.into_owned();
        let parts: Vec<String> = path
            .components()
            .skip(1)
            .filter_map(|c| match c {
                Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect();
        match parts.as_slice() {
            [apps, dir, file] if apps == "Apps" && file == "docker-compose.yml" => {
                if let Some(text) = read_text(entry, &path) {
                    composes.push((dir.clone(), text));
                }
            }
            [file] if file == "category-list.json" => {
                if let Some(text) = read_text(entry, &path) {
                    categories = parse_categories(&text).unwrap_or_else(|e| {
                        tracing::warn!(error = %e, "store categories ignored");
                        Vec::new()
                    });
                }
            }
            _ => {}
        }
    }

    let mut apps = Vec::with_capacity(composes.len());
    for (dir, text) in composes {
        match parse_app(&dir, &text) {
            Ok(app) if apps.iter().any(|a: &lar_domain::store::StoreApp| a.id == app.id) => {
                tracing::warn!(app = %dir, "store app ignored: duplicate id {}", app.id);
            }
            Ok(app) => apps.push(app),
            Err(e) => tracing::warn!(app = %dir, error = %e, "store app ignored"),
        }
    }
    apps.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(Catalog {
        apps,
        categories,
        refreshed_at: None,
    })
}

fn read_text(entry: impl Read, path: &Path) -> Option<String> {
    let mut text = String::new();
    match entry.take(MAX_FILE_BYTES).read_to_string(&mut text) {
        Ok(_) => Some(text),
        Err(e) => {
            tracing::warn!(path = %path.display(), error = %e, "store file ignored");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use flate2::Compression;
    use flate2::write::GzEncoder;

    use super::*;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/casaos-store");

    /// Packs the fixture store like GitHub does: one top folder, plus a broken app.
    fn fixture_archive(dir: &Path) -> PathBuf {
        let path = dir.join("store.tar.gz");
        let file = std::fs::File::create(&path).unwrap();
        let mut tar = tar::Builder::new(GzEncoder::new(file, Compression::fast()));
        tar.append_dir_all("CasaOS-AppStore-main", FIXTURES).unwrap();
        let broken = b"services: [";
        let mut header = tar::Header::new_gnu();
        header.set_size(broken.len() as u64);
        header.set_cksum();
        tar.append_data(
            &mut header,
            "CasaOS-AppStore-main/Apps/Broken/docker-compose.yml",
            &broken[..],
        )
        .unwrap();
        tar.into_inner().unwrap().finish().unwrap();
        path
    }

    #[test]
    fn reads_apps_and_categories_and_skips_broken_apps() {
        let dir = tempfile::tempdir().unwrap();
        let catalog = read_archive(&fixture_archive(dir.path())).unwrap();
        let ids: Vec<_> = catalog.apps.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["adminer", "openspeedtest", "syncthing"]);
        assert_eq!(catalog.categories.len(), 9);
    }

    #[tokio::test]
    async fn file_urls_read_local_archives() {
        let dir = tempfile::tempdir().unwrap();
        let archive = fixture_archive(dir.path());
        let source = CasaosArchiveSource::new(format!("file://{}", archive.display()), dir.path()).unwrap();
        let catalog = source.fetch().await.unwrap();
        assert_eq!(catalog.apps.len(), 3);
        assert!(catalog.refreshed_at.is_some());
    }

    #[tokio::test]
    async fn missing_archive_fails() {
        let dir = tempfile::tempdir().unwrap();
        let source = CasaosArchiveSource::new("file:///nonexistent/store.tar.gz", dir.path()).unwrap();
        assert!(source.fetch().await.is_err());
    }

    #[tokio::test]
    async fn downloads_with_curl_and_reports_its_errors() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let archive = fixture_archive(dir.path());
        // Stand-in curl: copies the fixture to the path after --output, or fails for /missing.
        let curl = dir.path().join("curl");
        std::fs::write(
            &curl,
            format!(
                "#!/bin/sh\nfor last; do :; done\ncase \"$last\" in *missing) echo 'curl: (22) 404' >&2; exit 22;; esac\nwhile [ \"$1\" != --output ]; do shift; done\ncp '{}' \"$2\"\n",
                archive.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&curl, std::fs::Permissions::from_mode(0o755)).unwrap();
        let work = dir.path().join("work");
        let source = CasaosArchiveSource::new("https://example.com/store.tar.gz", &work)
            .unwrap()
            .with_curl(&curl);
        assert_eq!(source.fetch().await.unwrap().apps.len(), 3);
        assert_eq!(
            std::fs::read_dir(&work).unwrap().count(),
            0,
            "the download is removed"
        );

        let missing = CasaosArchiveSource::new("https://example.com/missing", &work)
            .unwrap()
            .with_curl(&curl);
        let err = missing.fetch().await.unwrap_err();
        assert!(
            matches!(&err, DomainError::External { reason, .. } if reason == "curl: (22) 404"),
            "{err:?}"
        );
    }

    #[test]
    fn only_https_and_file_urls() {
        assert!(CasaosArchiveSource::new("http://example.com/x.tar.gz", "/tmp").is_err());
        assert!(CasaosArchiveSource::new("-o/etc/passwd", "/tmp").is_err());
        assert!(CasaosArchiveSource::new("file:///tmp/x.tar.gz", "/tmp").is_ok());
    }

    #[tokio::test]
    #[ignore = "downloads the real store from GitHub"]
    async fn downloads_the_real_store() {
        let dir = tempfile::tempdir().unwrap();
        let source = CasaosArchiveSource::new(
            "https://codeload.github.com/IceWhaleTech/CasaOS-AppStore/tar.gz/refs/heads/main",
            dir.path(),
        )
        .unwrap();
        let catalog = source.fetch().await.unwrap();
        assert!(catalog.apps.len() > 100, "{}", catalog.apps.len());
    }
}
