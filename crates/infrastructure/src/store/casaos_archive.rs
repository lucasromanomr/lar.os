//! Reads a CasaOS-format app store packed as `.zip` or `.tar.gz` (a GitHub
//! branch download or the store's own release zip) into a [`Catalog`].
//! Blocking: call it from `spawn_blocking`.

use std::io::{Read, Seek, SeekFrom};
use std::time::SystemTime;

use flate2::read::GzDecoder;
use lar_domain::DomainError;
use lar_domain::store::{AppId, Catalog, StoreApp, StoreCategory};
use serde::Deserialize;

use super::casaos_app;

/// Largest single Compose or list file read; anything bigger is skipped.
const MAX_FILE_BYTES: u64 = 1024 * 1024;
/// Largest uncompressed `.tar.gz` stream, against compression bombs. The
/// whole CasaOS repository, images included, is about 300 MB.
const MAX_UNPACKED_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Most Compose and list files kept from one archive, and their total size.
/// The CasaOS store has a few hundred apps of a few KB each; the budgets stop
/// a small but highly compressed archive from filling the Pi's memory.
const MAX_FILES: usize = 5_000;
const MAX_RETAINED_BYTES: u64 = 64 * 1024 * 1024;
const WHAT: &str = "app catalog";

/// Builds the catalog from an archive, read from its start. Broken apps are skipped and logged; an
/// archive without a single valid app is an error, so it never replaces a good cache.
pub(crate) fn read_catalog<R: Read + Seek>(
    mut archive: R,
    store_id: &str,
    etag: Option<String>,
    fetched_at: SystemTime,
) -> Result<Catalog, DomainError> {
    let mut magic = [0u8; 4];
    let rewind = |a: &mut R| {
        a.seek(SeekFrom::Start(0))
            .map_err(|e| DomainError::external(WHAT, e))
    };
    rewind(&mut archive)?;
    archive
        .read_exact(&mut magic)
        .map_err(|e| DomainError::external(WHAT, format!("archive too short: {e}")))?;
    rewind(&mut archive)?;
    let mut files = Files::default();
    match magic {
        [0x1f, 0x8b, ..] => read_tar_gz(archive, &mut files)?,
        [b'P', b'K', 3, 4] => read_zip(archive, &mut files)?,
        _ => return Err(DomainError::external(WHAT, "not a .zip or .tar.gz archive")),
    }
    files.into_catalog(store_id, etag, fetched_at)
}

/// The files of interest found so far, by path inside the archive.
struct Files {
    composes: Vec<(String, String)>,
    lists: Vec<(String, String)>,
    /// Bytes kept so far, and the budgets for count and bytes.
    retained: u64,
    max_files: usize,
    max_bytes: u64,
}

impl Default for Files {
    fn default() -> Self {
        Self {
            composes: Vec::new(),
            lists: Vec::new(),
            retained: 0,
            max_files: MAX_FILES,
            max_bytes: MAX_RETAINED_BYTES,
        }
    }
}

impl Files {
    fn wants(path: &str) -> bool {
        Self::app_dir(path).is_some() || Self::list_name(path).is_some()
    }

    /// `.../Apps/<dir>/docker-compose.yml` gives `<dir>`.
    fn app_dir(path: &str) -> Option<&str> {
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        match parts.as_slice() {
            [.., "Apps", dir, "docker-compose.yml" | "docker-compose.yaml"] => Some(dir),
            _ => None,
        }
    }

    /// One of the store-wide lists, outside `Apps/`.
    fn list_name(path: &str) -> Option<&str> {
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        match parts.as_slice() {
            [
                rest @ ..,
                name @ ("category-list.json" | "featured-apps.json" | "recommend-list.json"),
            ] if !rest.contains(&"Apps") => Some(name),
            _ => None,
        }
    }

    /// Keeps one wanted file. Past the archive-wide budgets the whole refresh
    /// fails, so a partial catalog never replaces the saved one.
    fn add(&mut self, path: &str, size: u64, content: impl Read) -> Result<(), DomainError> {
        if size > MAX_FILE_BYTES {
            tracing::warn!(path, size, "catalog file too big, skipped");
            return Ok(());
        }
        if self.composes.len() + self.lists.len() >= self.max_files {
            return Err(DomainError::external(WHAT, "archive has too many catalog files"));
        }
        let mut text = String::new();
        if let Err(e) = content.take(MAX_FILE_BYTES).read_to_string(&mut text) {
            tracing::warn!(path, error = %e, "catalog file unreadable, skipped");
            return Ok(());
        }
        self.retained += text.len() as u64;
        if self.retained > self.max_bytes {
            return Err(DomainError::external(
                WHAT,
                "archive's catalog files are too big in total",
            ));
        }
        if Self::app_dir(path).is_some() {
            self.composes.push((path.to_owned(), text));
        } else {
            self.lists.push((path.to_owned(), text));
        }
        Ok(())
    }

    /// The list called `name` closest to the archive root.
    fn list(&self, name: &str) -> Option<&str> {
        self.lists
            .iter()
            .filter(|(path, _)| Self::list_name(path) == Some(name))
            .min_by_key(|(path, _)| path.matches('/').count())
            .map(|(_, text)| text.as_str())
    }

    fn into_catalog(
        self,
        store_id: &str,
        etag: Option<String>,
        fetched_at: SystemTime,
    ) -> Result<Catalog, DomainError> {
        let mut apps: Vec<StoreApp> = Vec::with_capacity(self.composes.len());
        for (path, compose) in &self.composes {
            let Some(dir) = Self::app_dir(path) else { continue };
            match casaos_app::convert(dir, compose, store_id) {
                Ok(app) => apps.push(app),
                Err(reason) => tracing::warn!(app = dir, %reason, "store app skipped"),
            }
        }
        if apps.is_empty() {
            return Err(DomainError::external(WHAT, "archive has no valid apps"));
        }
        let categories = parse_list::<CategoryRow>(self.list("category-list.json"), "category-list.json")
            .into_iter()
            .filter(|c| !c.name.trim().is_empty())
            .map(|c| StoreCategory {
                name: c.name.trim().to_owned(),
                icon: c.font.filter(|f| !f.trim().is_empty()),
                count: 0,
            })
            .collect();
        let picks = |name: &str| -> Vec<AppId> {
            parse_list::<PickRow>(self.list(name), name)
                .into_iter()
                .filter_map(|p| AppId::normalize(&p.appid).ok())
                .collect()
        };
        Ok(Catalog::new(
            apps,
            categories,
            picks("featured-apps.json"),
            picks("recommend-list.json"),
            fetched_at,
            etag,
        ))
    }
}

#[derive(Deserialize)]
struct CategoryRow {
    name: String,
    font: Option<String>,
}

#[derive(Deserialize)]
struct PickRow {
    appid: String,
}

/// A JSON array of rows; a missing or broken list is logged and read as empty.
fn parse_list<T: for<'de> Deserialize<'de>>(text: Option<&str>, name: &str) -> Vec<T> {
    let Some(text) = text else { return Vec::new() };
    serde_json::from_str(text).unwrap_or_else(|e| {
        tracing::warn!(file = name, error = %e, "catalog list unreadable, ignored");
        Vec::new()
    })
}

fn read_tar_gz(archive: impl Read, files: &mut Files) -> Result<(), DomainError> {
    let unpacked = GzDecoder::new(archive).take(MAX_UNPACKED_BYTES);
    let mut tar = tar::Archive::new(unpacked);
    let entries = tar.entries().map_err(|e| DomainError::external(WHAT, e))?;
    for entry in entries {
        let entry = entry.map_err(|e| DomainError::external(WHAT, format!("broken .tar.gz: {e}")))?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let Ok(path) = entry.path() else { continue };
        let Some(path) = path.to_str().map(str::to_owned) else {
            continue;
        };
        if Files::wants(&path) {
            let size = entry.size();
            files.add(&path, size, entry)?;
        }
    }
    Ok(())
}

fn read_zip(archive: impl Read + Seek, files: &mut Files) -> Result<(), DomainError> {
    let mut zip = zip::ZipArchive::new(archive)
        .map_err(|e| DomainError::external(WHAT, format!("broken .zip: {e}")))?;
    for i in 0..zip.len() {
        let entry = match zip.by_index(i) {
            Ok(entry) => entry,
            Err(e) => {
                tracing::warn!(index = i, error = %e, "zip entry unreadable, skipped");
                continue;
            }
        };
        let Some(path) = entry.name().ok().map(|n| n.into_owned()) else {
            continue;
        };
        if !entry.is_file() || !Files::wants(&path) {
            continue;
        }
        let size = entry.size();
        files.add(&path, size, entry)?;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::{Cursor, Write};

    use flate2::Compression;
    use flate2::write::GzEncoder;

    use super::*;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/casaos");
    const CATEGORIES: &str =
        r#"[{"name":"Media","font":"play"},{"name":"Networking","font":"lan"},{"name":" "}]"#;
    const FEATURED: &str = r#"[{"appid":"qui"},{"appid":"missing"},{"appid":"DuckDNS"}]"#;

    /// Fixture apps plus a broken one and the lists, as (path, bytes) under `root`.
    pub(crate) fn sample_files(root: &str) -> Vec<(String, Vec<u8>)> {
        let mut files = Vec::new();
        for app in ["RDTClient", "dispatcharr", "Qui", "DuckDNS"] {
            let bytes = std::fs::read(format!("{FIXTURES}/Apps/{app}/docker-compose.yml")).unwrap();
            files.push((format!("{root}Apps/{app}/docker-compose.yml"), bytes));
            files.push((format!("{root}Apps/{app}/icon.png"), vec![0; 64]));
        }
        files.push((
            format!("{root}Apps/Broken/docker-compose.yml"),
            b"services: [".to_vec(),
        ));
        files.push((format!("{root}category-list.json"), CATEGORIES.into()));
        files.push((format!("{root}featured-apps.json"), FEATURED.into()));
        files.push((format!("{root}recommend-list.json"), b"not json".to_vec()));
        files.push((format!("{root}Apps/Qui/featured-apps.json"), b"[]".to_vec()));
        files
    }

    pub(crate) fn zip_of(files: &[(String, Vec<u8>)]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opts =
            zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (path, bytes) in files {
            zip.start_file(path.as_str(), opts).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn tar_gz_of(files: &[(String, Vec<u8>)]) -> Vec<u8> {
        let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        for (path, bytes) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(bytes.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            tar.append_data(&mut header, path, bytes.as_slice()).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    fn read(bytes: Vec<u8>) -> Result<Catalog, DomainError> {
        read_catalog(
            Cursor::new(bytes),
            "casaos",
            Some("\"e1\"".into()),
            SystemTime::UNIX_EPOCH,
        )
    }

    fn check(c: &Catalog) {
        let ids: Vec<&str> = c.apps().iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["dispatcharr", "duckdns", "qui", "rdtclient"]);
        let cats: Vec<(&str, u32, Option<&str>)> = c
            .categories()
            .iter()
            .map(|c| (c.name.as_str(), c.count, c.icon.as_deref()))
            .collect();
        assert_eq!(cats, [("Media", 3, Some("play")), ("Networking", 1, Some("lan"))]);
        let featured: Vec<&str> = c.featured().iter().map(AppId::as_str).collect();
        assert_eq!(featured, ["qui", "duckdns"]);
        assert!(c.recommended().is_empty());
        assert_eq!(c.source_etag(), Some("\"e1\""));
    }

    #[test]
    fn reads_a_github_branch_zip() {
        check(&read(zip_of(&sample_files("CasaOS-AppStore-main/"))).unwrap());
    }

    #[test]
    fn reads_the_release_zip_layout() {
        let root = "build/sysroot/var/lib/casaos/appstore/default.new/";
        check(&read(zip_of(&sample_files(root))).unwrap());
    }

    #[test]
    fn reads_a_tar_gz() {
        check(&read(tar_gz_of(&sample_files("CasaOS-AppStore-main/"))).unwrap());
    }

    #[test]
    fn skips_oversized_files() {
        let mut files = sample_files("");
        let mut huge = files[0].1.clone();
        huge.resize(usize::try_from(MAX_FILE_BYTES).unwrap() + 1, b'\n');
        files[0].1 = huge;
        let c = read(zip_of(&files)).unwrap();
        assert!(c.apps().iter().all(|a| a.id.as_str() != "rdtclient"));
        assert_eq!(c.apps().len(), 3);
    }

    #[test]
    fn archive_wide_budgets_fail_the_whole_read() {
        let compose = "services: {}";
        let mut few = Files {
            max_files: 2,
            ..Files::default()
        };
        few.add("Apps/a/docker-compose.yml", 12, compose.as_bytes())
            .unwrap();
        few.add("Apps/b/docker-compose.yml", 12, compose.as_bytes())
            .unwrap();
        assert!(
            few.add("Apps/c/docker-compose.yml", 12, compose.as_bytes())
                .is_err()
        );
        let mut small = Files {
            max_bytes: 20,
            ..Files::default()
        };
        small
            .add("Apps/a/docker-compose.yml", 12, compose.as_bytes())
            .unwrap();
        assert!(
            small
                .add("Apps/b/docker-compose.yml", 12, compose.as_bytes())
                .is_err()
        );
    }

    #[test]
    fn rejects_archives_without_apps() {
        let only_lists: Vec<_> = sample_files("")
            .into_iter()
            .filter(|(p, _)| p.ends_with(".json"))
            .collect();
        assert!(read(zip_of(&only_lists)).is_err());
        assert!(read(b"<html>not an archive</html>".to_vec()).is_err());
        assert!(read(b"PK".to_vec()).is_err());
        let mut truncated = zip_of(&sample_files(""));
        truncated.truncate(100);
        assert!(read(truncated).is_err());
    }

    /// Measures the parser against a real checkout of the CasaOS store:
    /// `LAR_CASAOS_STORE_DIR=/path/to/CasaOS-AppStore cargo test -p lar-infrastructure real_store -- --ignored --nocapture`
    #[test]
    #[ignore = "needs a local CasaOS-AppStore checkout"]
    fn real_store() {
        let dir = std::env::var("LAR_CASAOS_STORE_DIR").expect("set LAR_CASAOS_STORE_DIR");
        let mut files = Vec::new();
        let mut total = 0;
        for name in ["category-list.json", "featured-apps.json", "recommend-list.json"] {
            files.push((name.to_owned(), std::fs::read(format!("{dir}/{name}")).unwrap()));
        }
        for entry in std::fs::read_dir(format!("{dir}/Apps")).unwrap() {
            let entry = entry.unwrap();
            let compose = entry.path().join("docker-compose.yml");
            if let Ok(bytes) = std::fs::read(&compose) {
                total += 1;
                let name = entry.file_name().into_string().unwrap();
                files.push((format!("Apps/{name}/docker-compose.yml"), bytes));
            }
        }
        let zip = zip_of(&files);
        let started = std::time::Instant::now();
        let c = read(zip).unwrap();
        let elapsed = started.elapsed();
        println!(
            "composes: {total}, accepted: {}, rejected: {}, categories: {}, featured: {}, recommended: {}, arm64: {}, with web port: {}, with pt_BR tagline: {}, took {elapsed:?}",
            c.apps().len(),
            total - c.apps().len(),
            c.categories().len(),
            c.featured().len(),
            c.recommended().len(),
            c.apps().iter().filter(|a| a.supports("arm64")).count(),
            c.apps().iter().filter(|a| a.web_port.is_some()).count(),
            c.apps().iter().filter(|a| a.tagline.pt_br.is_some()).count(),
        );
    }
}
