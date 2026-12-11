//! Turns the files of a Runtipi app store archive into a [`Catalog`]:
//! `apps/<id>/config.json` next to a dynamic `docker-compose.json`, with an
//! optional `metadata/description.md` and `metadata/logo.jpg`.

use std::collections::HashMap;
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::store::{Catalog, StoreApp};

use super::runtipi_app::{self, RuntipiFiles};
use super::store_archive::parts;

/// The kind of file of an app, from its path: (`<...>/apps/<id>`, which).
fn app_file(path: &str) -> Option<(String, &'static str)> {
    let p = parts(path);
    let (file, at) = match p.as_slice() {
        [.., "apps", _, "config.json"] => ("config", p.len() - 1),
        [.., "apps", _, "docker-compose.json"] => ("compose", p.len() - 1),
        [.., "apps", _, "metadata", "description.md"] => ("description", p.len() - 2),
        _ => return None,
    };
    Some((p[..at].join("/"), file))
}

/// Whether a Runtipi store needs the file at `path`.
pub(crate) fn wants(path: &str) -> bool {
    app_file(path).is_some()
}

/// Whether the archive holds Runtipi apps (a config with a dynamic compose).
pub(crate) fn is_runtipi(files: &[(String, String)]) -> bool {
    files
        .iter()
        .any(|(path, _)| app_file(path).is_some_and(|(_, f)| f == "compose"))
}

/// The link of a file inside a GitHub branch download, when `source_url` is
/// one (`https://github.com/<owner>/<repo>/archive/refs/heads/<branch>.zip`):
/// the archive's top folder is replaced by the raw-file host's prefix.
pub(crate) fn github_raw(source_url: &str, path_in_archive: &str) -> Option<String> {
    let rest = source_url.strip_prefix("https://github.com/")?;
    let (repo, branch) = rest.split_once("/archive/refs/heads/")?;
    let branch = branch
        .strip_suffix(".zip")
        .or_else(|| branch.strip_suffix(".tar.gz"))?;
    let (_, inside) = path_in_archive.split_once('/')?;
    Some(format!(
        "https://raw.githubusercontent.com/{repo}/{branch}/{inside}"
    ))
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
    let mut by_app: HashMap<String, HashMap<&str, &str>> = HashMap::new();
    for (path, text) in files {
        if let Some((dir, which)) = app_file(path) {
            by_app.entry(dir).or_default().insert(which, text.as_str());
        }
    }
    let mut apps: Vec<StoreApp> = Vec::new();
    for (dir, found) in &by_app {
        let (Some(config), Some(compose)) = (found.get("config"), found.get("compose")) else {
            continue;
        };
        let app = RuntipiFiles {
            config,
            compose,
            description: found.get("description").copied(),
            icon: github_raw(source_url, &format!("{dir}/metadata/logo.jpg")),
        };
        match runtipi_app::convert(&app, store_id) {
            Ok(app) => apps.push(app),
            Err(reason) => tracing::info!(app = dir.as_str(), %reason, "Runtipi app skipped"),
        }
    }
    if apps.is_empty() {
        return Err(DomainError::external(
            "app catalog",
            "Runtipi store has no app LarOS can run",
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

    const URL: &str = "https://github.com/acme/tipi-store/archive/refs/heads/main.zip";

    fn app(root: &str, id: &str, available: bool) -> Vec<(String, Vec<u8>)> {
        let config = format!(
            r#"{{"id": "{id}", "name": "{id}", "available": {available}, "port": 8100, "categories": ["utilities"]}}"#
        );
        let compose = format!(
            r#"{{"schemaVersion": 2, "services": [{{"name": "{id}", "image": "x", "isMain": true, "internalPort": 80}}]}}"#
        );
        vec![
            (format!("{root}apps/{id}/config.json"), config.into_bytes()),
            (
                format!("{root}apps/{id}/docker-compose.json"),
                compose.into_bytes(),
            ),
            (
                format!("{root}apps/{id}/docker-compose.yml"),
                b"services: {}".to_vec(),
            ),
            (
                format!("{root}apps/{id}/metadata/description.md"),
                format!("About {id}").into_bytes(),
            ),
        ]
    }

    #[test]
    fn reads_a_store_branch_zip() {
        let root = "tipi-store-main/";
        let mut files = app(root, "whoami", true);
        files.extend(app(root, "gone", false));
        files.push((
            format!("{root}apps/legacy/config.json"),
            br#"{"id": "legacy"}"#.to_vec(),
        ));
        files.push((format!("{root}README.md"), b"# store".to_vec()));
        let fetched = read_catalog(
            Cursor::new(zip_of(&files)),
            "acme",
            URL,
            None,
            SystemTime::UNIX_EPOCH,
        )
        .unwrap();
        assert_eq!(fetched.kind, SourceKind::Runtipi);
        let apps = fetched.catalog.apps();
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].id.as_str(), "whoami");
        assert_eq!(apps[0].description.en, "About whoami");
        assert_eq!(apps[0].category, "Utilities");
        assert_eq!(
            apps[0].icon,
            "https://raw.githubusercontent.com/acme/tipi-store/main/apps/whoami/metadata/logo.jpg"
        );
    }

    #[test]
    fn raw_links_only_for_github_branch_downloads() {
        assert_eq!(
            github_raw("https://example.com/store.zip", "root/apps/x/logo.jpg"),
            None
        );
        assert_eq!(
            github_raw(
                "https://github.com/a/b/archive/refs/heads/dev.tar.gz",
                "b-dev/apps/x/logo.jpg"
            )
            .as_deref(),
            Some("https://raw.githubusercontent.com/a/b/dev/apps/x/logo.jpg")
        );
    }
}
