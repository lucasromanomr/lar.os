//! Turns one manifest-based app (`umbrel-app.yml` with its `docker-compose.yml`)
//! into a [`StoreApp`]. Pure: no I/O.

use lar_domain::apps::WebScheme;
use lar_domain::store::{AppId, LocalizedText, StoreApp};
use serde::Deserialize;
use serde_json::Value;

use super::casaos_app::web_path;
use super::casaos_meta::text;
use super::umbrel_compose;

/// The parts of `umbrel-app.yml` LarOS uses.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Manifest {
    id: String,
    name: String,
    tagline: String,
    icon: String,
    category: String,
    version: Value,
    port: Option<u16>,
    description: String,
    developer: String,
    submitter: String,
    gallery: Vec<String>,
    release_notes: String,
    dependencies: Vec<String>,
    path: String,
    default_username: String,
    default_password: String,
    deterministic_password: bool,
    tor_only: bool,
}

/// Converts one app. `gallery` is where the store keeps images it names by file
/// name alone (the original source); the error says why the app was skipped.
pub(crate) fn convert(
    manifest: &str,
    compose: &str,
    store_id: &str,
    gallery: Option<&str>,
) -> Result<StoreApp, String> {
    let m: Manifest = serde_json::from_value(umbrel_compose::first_document(manifest)?)
        .map_err(|e| format!("invalid umbrel-app.yml: {e}"))?;
    let id = AppId::normalize(&m.id).map_err(|e| e.to_string())?;
    if !m.dependencies.is_empty() {
        return Err("needs other umbrelOS apps".into());
    }
    if m.tor_only {
        return Err("only reachable over Tor".into());
    }
    if m.deterministic_password {
        return Err("signs in with a password derived from the umbrelOS seed".into());
    }
    let adapted = umbrel_compose::adapt(compose, &m.id, m.port)?;
    let name = m.name.trim();
    let image = |file: &str| -> Option<String> {
        web_link(file).or_else(|| {
            let file = file.trim();
            let plain = !file.is_empty()
                && file
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
            gallery
                .filter(|_| plain && !file.starts_with('.'))
                .map(|host| format!("{host}{}/{file}", m.id))
        })
    };
    let icon = if m.icon.trim().is_empty() {
        "icon.svg"
    } else {
        m.icon.as_str()
    };
    Ok(StoreApp {
        store_id: store_id.to_owned(),
        source_app_id: Some(m.id.clone()),
        name: if name.is_empty() {
            m.id.clone()
        } else {
            name.to_owned()
        },
        tagline: plain(&m.tagline),
        description: plain(&m.description),
        release_notes: plain(&m.release_notes),
        notes: sign_in(&m.default_username, &m.default_password),
        category: title_case(&m.category),
        developer: m.developer.trim().to_owned(),
        author: m.submitter.trim().to_owned(),
        icon: image(icon).unwrap_or_default(),
        thumbnail: None,
        screenshots: m.gallery.iter().filter_map(|g| image(g)).collect(),
        architectures: Vec::new(),
        web_port: adapted.web_port,
        web_path: web_path(Some(m.path)),
        web_scheme: WebScheme::from_catalog(None),
        version: text(&m.version).unwrap_or_else(|| "latest".to_owned()),
        updated_at: None,
        compose: adapted.compose,
        main_service: adapted.main_service,
        id,
    })
}

fn plain(s: &str) -> LocalizedText {
    LocalizedText::new(s.trim(), None)
}

/// Only absolute `https://` links: official manifest-based stores name gallery files
/// relative to a host of their own, which LarOS does not guess.
fn web_link(s: &str) -> Option<String> {
    let s = s.trim();
    s.starts_with("https://").then(|| s.to_owned())
}

/// `media` → `Media`, matching the Compose category names.
fn title_case(s: &str) -> String {
    let s = s.trim();
    let mut chars = s.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The default sign-in, written like Compose notes (values in `` ` ``).
fn sign_in(user: &str, password: &str) -> LocalizedText {
    let (user, password) = (user.trim(), password.trim());
    let en = match (user.is_empty(), password.is_empty()) {
        (true, true) => String::new(),
        (false, true) => format!("Default user: `{user}`"),
        (true, false) => format!("Default password: `{password}`"),
        (false, false) => format!("Default user: `{user}`\nDefault password: `{password}`"),
    };
    LocalizedText::new(en, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = "---
manifestVersion: 1
id: sparkles-hello-world
name: Hello World
tagline: Says hello
icon: https://example.com/icon.svg
category: developer
version: \"1.0.0\"
port: 4000
description: >-
  A demo app.
developer: Umbrel
submitter: Sparkles
gallery:
  - https://example.com/1.jpg
  - 2.jpg
releaseNotes: First release
dependencies: []
path: \"/admin\"
defaultUsername: admin
defaultPassword: \"\"
---
";
    const COMPOSE: &str = "services:\n  app_proxy:\n    environment: {APP_HOST: sparkles-hello-world_server_1, APP_PORT: 3000}\n  server:\n    image: hello:1\n";

    #[test]
    fn converts_the_manifest_and_compose() {
        let app = convert(MANIFEST, COMPOSE, "sparkles", None).unwrap();
        assert_eq!(app.id.as_str(), "sparkles-hello-world");
        assert_eq!(app.source_app_id.as_deref(), Some("sparkles-hello-world"));
        assert_eq!(app.name, "Hello World");
        assert_eq!(app.tagline.en, "Says hello");
        assert_eq!(app.category, "Developer");
        assert_eq!(app.version, "1.0.0");
        assert_eq!(app.author, "Sparkles");
        assert_eq!(app.icon, "https://example.com/icon.svg");
        assert_eq!(app.screenshots, ["https://example.com/1.jpg"]);
        assert_eq!(app.web_port, Some(4000));
        assert_eq!(app.web_path, "/admin");
        assert_eq!(app.main_service, "server");
        assert_eq!(app.notes.en, "Default user: `admin`");
        assert!(app.architectures.is_empty());
        assert!(!app.compose.contains("app_proxy"));
    }

    #[test]
    fn links_images_of_the_official_store() {
        let manifest =
            "id: jellyfin\nname: Jellyfin\ngallery: [1.webp, ../x.png, https://cdn.example/2.png]\n";
        let app = convert(manifest, COMPOSE, "umbrel", Some("https://gallery.example/")).unwrap();
        assert_eq!(app.icon, "https://gallery.example/jellyfin/icon.svg");
        assert_eq!(
            app.screenshots,
            [
                "https://gallery.example/jellyfin/1.webp",
                "https://cdn.example/2.png"
            ]
        );
        let elsewhere = convert(manifest, COMPOSE, "s", None).unwrap();
        assert_eq!(elsewhere.icon, "");
        assert_eq!(elsewhere.screenshots, ["https://cdn.example/2.png"]);
    }

    #[test]
    fn skips_apps_that_need_umbrel_itself() {
        for (key, value) in [
            ("dependencies", "[bitcoin]"),
            ("torOnly", "true"),
            ("deterministicPassword", "true"),
        ] {
            let manifest = format!("id: x\nname: X\n{key}: {value}\n");
            assert!(convert(&manifest, COMPOSE, "s", None).is_err(), "{key}");
        }
        assert!(convert("id: ''\nname: X\n", COMPOSE, "s", None).is_err());
        assert!(convert("id: [", COMPOSE, "s", None).is_err());
    }
}
