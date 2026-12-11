//! Turns one Runtipi app (`config.json`, `docker-compose.json` and the
//! optional `metadata/description.md`) into a [`StoreApp`]. Pure: no I/O.

use lar_domain::apps::WebScheme;
use lar_domain::store::{AppId, LocalizedText, StoreApp};
use serde::Deserialize;

use super::casaos_app::web_path;
use super::runtipi_compose::{self, FormVar};

/// The parts of `config.json` LarOS uses.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Config {
    id: String,
    name: String,
    available: Option<bool>,
    deprecated: bool,
    port: Option<u16>,
    version: String,
    categories: Vec<String>,
    short_desc: String,
    description: String,
    author: String,
    url_suffix: String,
    https: bool,
    supported_architectures: Vec<String>,
    /// Milliseconds since 1970.
    updated_at: Option<i64>,
    form_fields: Vec<FormField>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct FormField {
    env_variable: String,
    default: Option<serde_json::Value>,
}

/// The files of one app; `icon` is a link to its logo, when one can be made.
pub(crate) struct RuntipiFiles<'a> {
    pub config: &'a str,
    pub compose: &'a str,
    pub description: Option<&'a str>,
    pub icon: Option<String>,
}

/// Converts one app. The error says why the app was skipped.
pub(crate) fn convert(files: &RuntipiFiles<'_>, store_id: &str) -> Result<StoreApp, String> {
    let c: Config = serde_json::from_str(files.config).map_err(|e| format!("invalid config.json: {e}"))?;
    if c.available == Some(false) || c.deprecated {
        return Err("marked unavailable or deprecated".into());
    }
    let id = AppId::normalize(&c.id).map_err(|e| e.to_string())?;
    let form: Vec<FormVar> = c
        .form_fields
        .iter()
        .filter(|f| !f.env_variable.is_empty())
        .map(|f| FormVar {
            name: f.env_variable.clone(),
            default: f.default.as_ref().and_then(super::casaos_meta::text),
        })
        .collect();
    let adapted = runtipi_compose::adapt(files.compose, c.port, &form)?;
    let long = files.description.map(str::trim).filter(|d| !d.is_empty());
    let name = c.name.trim();
    Ok(StoreApp {
        store_id: store_id.to_owned(),
        source_app_id: Some(c.id.clone()),
        name: if name.is_empty() {
            c.id.clone()
        } else {
            name.to_owned()
        },
        tagline: plain(&c.short_desc),
        description: plain(long.unwrap_or(&c.description)),
        release_notes: LocalizedText::default(),
        notes: LocalizedText::default(),
        category: c.categories.first().map(|s| title_case(s)).unwrap_or_default(),
        developer: c.author.trim().to_owned(),
        author: String::new(),
        icon: files.icon.clone().unwrap_or_default(),
        thumbnail: None,
        screenshots: Vec::new(),
        architectures: c
            .supported_architectures
            .iter()
            .map(|a| a.to_ascii_lowercase())
            .collect(),
        web_port: adapted.web_port,
        web_path: web_path(Some(c.url_suffix)),
        web_scheme: WebScheme::from_catalog(c.https.then_some("https")),
        version: if c.version.trim().is_empty() {
            "latest".into()
        } else {
            c.version.trim().to_owned()
        },
        updated_at: c.updated_at.and_then(day_of),
        compose: adapted.compose,
        main_service: adapted.main_service,
        id,
    })
}

fn plain(s: &str) -> LocalizedText {
    LocalizedText::new(s.trim(), None)
}

/// `media` → `Media`, matching the CasaOS category names.
fn title_case(s: &str) -> String {
    let mut chars = s.trim().chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Milliseconds since 1970 as the `YYYY-MM-DD` (UTC) the store sorts by.
fn day_of(ms: i64) -> Option<String> {
    let days = ms.div_euclid(86_400_000);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (1970..=9999)
        .contains(&year)
        .then(|| format!("{year:04}-{month:02}-{day:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = r#"{
      "name": "Jellyfin", "id": "jellyfin", "available": true, "port": 8091,
      "version": "10.9", "categories": ["media"], "short_desc": "A media server",
      "description": "Short.", "author": "jellyfin.org",
      "supported_architectures": ["arm64", "AMD64"], "updated_at": 1691943801422,
      "form_fields": [{"type": "text", "env_variable": "USER_NAME", "default": "me"}]
    }"#;
    const COMPOSE: &str = r#"{"schemaVersion": 2, "services": [{"name": "jellyfin", "image": "jf:10.9", "isMain": true, "internalPort": 8096, "environment": [{"key": "U", "value": "${USER_NAME}"}]}]}"#;

    fn files<'a>(config: &'a str, description: Option<&'a str>) -> RuntipiFiles<'a> {
        RuntipiFiles {
            config,
            compose: COMPOSE,
            description,
            icon: Some("https://raw.example/logo.jpg".into()),
        }
    }

    #[test]
    fn converts_the_config() {
        let app = convert(&files(CONFIG, Some("# Jellyfin\nLong text.")), "tipi").unwrap();
        assert_eq!(app.id.as_str(), "jellyfin");
        assert_eq!(app.name, "Jellyfin");
        assert_eq!(app.tagline.en, "A media server");
        assert_eq!(app.description.en, "# Jellyfin\nLong text.");
        assert_eq!(app.category, "Media");
        assert_eq!(app.developer, "jellyfin.org");
        assert_eq!(app.architectures, ["arm64", "amd64"]);
        assert_eq!(app.updated_at.as_deref(), Some("2023-08-13"));
        assert_eq!(app.web_port, Some(8091));
        assert_eq!(app.icon, "https://raw.example/logo.jpg");
        assert!(
            app.compose.contains("U: me") || app.compose.contains("U: 'me'"),
            "{}",
            app.compose
        );
        let short = convert(&files(CONFIG, None), "tipi").unwrap();
        assert_eq!(short.description.en, "Short.");
    }

    #[test]
    fn skips_unavailable_and_broken_apps() {
        let off = CONFIG.replace(r#""available": true"#, r#""available": false"#);
        assert!(convert(&files(&off, None), "t").is_err());
        assert!(convert(&files(r#"{"id": "x", "deprecated": true}"#, None), "t").is_err());
        assert!(convert(&files("{", None), "t").is_err());
    }

    #[test]
    fn dates_from_milliseconds() {
        assert_eq!(day_of(0).as_deref(), Some("1970-01-01"));
        assert_eq!(day_of(951_782_400_000).as_deref(), Some("2000-02-29"));
        assert_eq!(day_of(-1), None);
    }
}
