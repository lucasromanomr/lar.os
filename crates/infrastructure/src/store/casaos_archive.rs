//! Turns the files of a CasaOS-format store archive into a [`Catalog`]:
//! `Apps/<dir>/docker-compose.yml` with `x-casaos`, plus the store-wide lists.

use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::store::{AppId, Catalog, StoreApp, StoreCategory};
use serde::Deserialize;

use super::casaos_app;
use super::store_archive::parts;

const WHAT: &str = "app catalog";

/// Whether a CasaOS store needs the file at `path`.
pub(crate) fn wants(path: &str) -> bool {
    app_dir(path).is_some() || list_name(path).is_some()
}

/// `.../Apps/<dir>/docker-compose.yml` gives `<dir>`.
fn app_dir(path: &str) -> Option<&str> {
    match parts(path).as_slice() {
        [.., "Apps", dir, "docker-compose.yml" | "docker-compose.yaml"] => Some(dir),
        _ => None,
    }
}

/// One of the store-wide lists, outside `Apps/`.
fn list_name(path: &str) -> Option<&str> {
    match parts(path).as_slice() {
        [
            rest @ ..,
            name @ ("category-list.json" | "featured-apps.json" | "recommend-list.json"),
        ] if !rest.contains(&"Apps") => Some(name),
        _ => None,
    }
}

/// Builds the catalog. Broken apps are skipped and logged; no valid app at
/// all is an error, so a wrong archive never replaces a good cache.
pub(crate) fn into_catalog(
    files: &[(String, String)],
    store_id: &str,
    etag: Option<String>,
    fetched_at: SystemTime,
) -> Result<Catalog, DomainError> {
    let mut apps: Vec<StoreApp> = Vec::new();
    for (path, compose) in files {
        let Some(dir) = app_dir(path) else { continue };
        match casaos_app::convert(dir, compose, store_id) {
            Ok(app) => apps.push(app),
            Err(reason) => tracing::warn!(app = dir, %reason, "store app skipped"),
        }
    }
    if apps.is_empty() {
        return Err(DomainError::external(WHAT, "archive has no valid apps"));
    }
    let list = |name: &str| list(files, name);
    let categories = parse_list::<CategoryRow>(list("category-list.json"), "category-list.json")
        .into_iter()
        .filter(|c| !c.name.trim().is_empty())
        .map(|c| StoreCategory {
            name: c.name.trim().to_owned(),
            icon: c.font.filter(|f| !f.trim().is_empty()),
            count: 0,
        })
        .collect();
    let picks = |name: &str| -> Vec<AppId> {
        parse_list::<PickRow>(list(name), name)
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

/// The list called `name` closest to the archive root.
fn list<'a>(files: &'a [(String, String)], name: &str) -> Option<&'a str> {
    files
        .iter()
        .filter(|(path, _)| list_name(path) == Some(name))
        .min_by_key(|(path, _)| path.matches('/').count())
        .map(|(_, text)| text.as_str())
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

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Cursor;

    use lar_domain::store::SourceKind;

    use super::super::archive_catalog::read_catalog;
    use super::super::store_archive::tests::{tar_gz_of, zip_of};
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

    fn read(bytes: Vec<u8>) -> Result<Catalog, DomainError> {
        let fetched = read_catalog(
            Cursor::new(bytes),
            "casaos",
            "https://example.com/store.zip",
            Some("\"e1\"".into()),
            SystemTime::UNIX_EPOCH,
        )?;
        assert_eq!(fetched.kind, SourceKind::Casaos);
        Ok(fetched.catalog)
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
