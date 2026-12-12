//! Turns the files of a manifest-based community store archive into a [`Catalog`]:
//! one folder per app holding `umbrel-app.yml` and `docker-compose.yml`.

use std::collections::HashMap;
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::store::{Catalog, StoreApp};

use super::store_archive::parts;
use super::umbrel_app;

const MANIFEST: &str = "umbrel-app.yml";
const COMPOSES: [&str; 2] = ["docker-compose.yml", "docker-compose.yaml"];

/// Whether a manifest-based store needs the file at `path`.
pub(crate) fn wants(path: &str) -> bool {
    match parts(path).as_slice() {
        [.., _, name] => *name == MANIFEST || COMPOSES.contains(name),
        _ => false,
    }
}

/// Whether the archive holds manifest-based apps.
pub(crate) fn is_umbrel(files: &[(String, String)]) -> bool {
    files
        .iter()
        .any(|(path, _)| split(path).is_some_and(|(_, n)| n == MANIFEST))
}

/// Where the original source keeps its apps' icons and screenshots: its
/// manifests name them relative to `<host><app-id>/`. Other stores give full links.
fn gallery_host(source_url: &str) -> Option<&'static str> {
    source_url
        .starts_with("https://github.com/getumbrel/umbrel-apps/")
        .then_some("https://getumbrel.github.io/umbrel-apps-gallery/")
}

/// `<...>/<dir>/<name>` as (`<...>/<dir>`, `<name>`).
fn split(path: &str) -> Option<(&str, &str)> {
    path.trim_end_matches('/').rsplit_once('/')
}

/// Builds the catalog. Apps that cannot run on LarOS are skipped and
/// logged; no app left is an error, so a wrong archive never replaces a good cache.
pub(crate) fn into_catalog(
    files: &[(String, String)],
    store_id: &str,
    source_url: &str,
    etag: Option<String>,
    fetched_at: SystemTime,
) -> Result<Catalog, DomainError> {
    let composes: HashMap<&str, &str> = files
        .iter()
        .filter_map(|(path, text)| {
            let (dir, name) = split(path)?;
            COMPOSES.contains(&name).then_some((dir, text.as_str()))
        })
        .collect();
    let mut apps: Vec<StoreApp> = Vec::new();
    for (path, manifest) in files {
        let Some((dir, MANIFEST)) = split(path) else {
            continue;
        };
        let Some(compose) = composes.get(dir) else {
            tracing::warn!(app = dir, "umbrelOS app without docker-compose.yml skipped");
            continue;
        };
        match umbrel_app::convert(manifest, compose, store_id, gallery_host(source_url)) {
            Ok(app) => apps.push(app),
            Err(reason) => tracing::info!(app = dir, %reason, "manifest catalog app skipped"),
        }
    }
    if apps.is_empty() {
        return Err(DomainError::external(
            "app catalog",
            "this catalog has no app LarOS can run",
        ));
    }
    Ok(Catalog::new(
        apps,
        Vec::new(),
        Vec::new(),
        Vec::new(),
        fetched_at,
        etag,
    ))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use lar_domain::store::SourceKind;

    use super::super::archive_catalog::read_catalog;
    use super::super::store_archive::tests::zip_of;
    use super::*;

    fn app(root: &str, id: &str, extra: &str) -> Vec<(String, Vec<u8>)> {
        let manifest = format!("---\nid: {id}\nname: {id}\ncategory: media\nport: 4000\n{extra}---\n");
        let compose = format!(
            "services:\n  app_proxy:\n    environment: {{APP_HOST: {id}_web_1, APP_PORT: 80}}\n  web:\n    image: nginx\n"
        );
        vec![
            (format!("{root}{id}/umbrel-app.yml"), manifest.into_bytes()),
            (format!("{root}{id}/docker-compose.yml"), compose.into_bytes()),
        ]
    }

    #[test]
    fn reads_a_community_store_branch_zip() {
        let root = "umbrel-community-app-store-master/";
        let mut files = vec![(
            format!("{root}umbrel-app-store.yml"),
            b"id: sparkles\nname: Sparkles\n".to_vec(),
        )];
        files.extend(app(root, "sparkles-hello", ""));
        files.extend(app(root, "sparkles-node", "dependencies: [bitcoin]\n"));
        files.push((
            format!("{root}sparkles-lonely/umbrel-app.yml"),
            b"id: sparkles-lonely\n".to_vec(),
        ));
        files.push((format!("{root}README.md"), b"# store".to_vec()));
        let fetched = read_catalog(
            Cursor::new(zip_of(&files)),
            "sparkles",
            "",
            None,
            SystemTime::UNIX_EPOCH,
        )
        .unwrap();
        assert_eq!(fetched.kind, SourceKind::Umbrel);
        let ids: Vec<&str> = fetched.catalog.apps().iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["sparkles-hello"]);
        let categories: Vec<(&str, u32)> = fetched
            .catalog
            .categories()
            .iter()
            .map(|c| (c.name.as_str(), c.count))
            .collect();
        assert_eq!(categories, [("Media", 1)]);
    }

    #[test]
    fn a_store_with_nothing_runnable_is_an_error() {
        let files = app("", "x", "torOnly: true\n");
        assert!(read_catalog(Cursor::new(zip_of(&files)), "s", "", None, SystemTime::UNIX_EPOCH).is_err());
    }
}
