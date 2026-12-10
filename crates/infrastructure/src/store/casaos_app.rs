//! Turns one CasaOS-format `docker-compose.yml` (with its `x-casaos` metadata)
//! into a [`StoreApp`]. Pure: no I/O.

use lar_domain::apps::WebScheme;
use lar_domain::store::{AppId, LocalizedText, StoreApp};
use serde_json::{Map, Value};

/// Converts the Compose file found in `Apps/<dir>/`. The error says why the app was skipped.
pub(crate) fn convert(dir: &str, compose: &str, store_id: &str) -> Result<StoreApp, String> {
    let doc: Value = serde_saphyr::from_str(compose).map_err(|e| format!("invalid YAML: {e}"))?;
    let services = doc
        .get("services")
        .and_then(Value::as_object)
        .filter(|s| !s.is_empty())
        .ok_or("no services")?;
    let meta = doc
        .get("x-casaos")
        .and_then(Value::as_object)
        .ok_or("no x-casaos metadata")?;
    let id = AppId::normalize(dir).map_err(|e| e.to_string())?;
    let port_map = field(meta, "port_map")
        .and_then(|p| p.parse::<u16>().ok())
        .filter(|p| *p != 0);
    let main_service = main_service(meta, services, port_map)?;
    let main = services.get(&main_service);
    let name = localized(meta.get("title")).en;

    Ok(StoreApp {
        store_id: store_id.to_owned(),
        source_app_id: field(meta, "id"),
        name: if name.is_empty() { dir.to_owned() } else { name },
        tagline: localized(meta.get("tagline")),
        description: localized(meta.get("description")),
        release_notes: localized(meta.get("release_notes")),
        category: field(meta, "category").unwrap_or_default(),
        developer: field(meta, "developer").unwrap_or_default(),
        author: field(meta, "author").unwrap_or_default(),
        icon: field(meta, "icon").unwrap_or_default(),
        thumbnail: field(meta, "thumbnail"),
        screenshots: list(meta.get("screenshot_link").or_else(|| meta.get("screenshot"))),
        architectures: list(meta.get("architectures"))
            .into_iter()
            .map(|a| a.to_ascii_lowercase())
            .collect(),
        web_port: port_map.or_else(|| main.and_then(first_published_port)),
        web_path: web_path(field(meta, "index")),
        web_scheme: WebScheme::from_catalog(field(meta, "scheme").as_deref()),
        version: field(meta, "version")
            .or_else(|| main.and_then(image_tag))
            .unwrap_or_else(|| "latest".to_owned()),
        updated_at: field(meta, "update_at"),
        compose: compose.to_owned(),
        main_service,
        id,
    })
}

/// `x-casaos.main` when it names a service; otherwise the only service, the
/// one publishing the web port, or the first by name.
fn main_service(
    meta: &Map<String, Value>,
    services: &Map<String, Value>,
    port: Option<u16>,
) -> Result<String, String> {
    if let Some(main) = field(meta, "main") {
        return if services.contains_key(&main) {
            Ok(main)
        } else {
            Err(format!("main service \"{main}\" is not in services"))
        };
    }
    let publishing = port.and_then(|p| {
        services
            .iter()
            .find(|(_, s)| ports(s).any(|q| published(q) == Some(p)))
            .map(|(name, _)| name)
    });
    publishing
        .or_else(|| services.keys().next())
        .cloned()
        .ok_or_else(|| "no services".to_owned())
}

/// A scalar as text; blank counts as missing.
fn text(v: &Value) -> Option<String> {
    let s = match v {
        Value::String(s) => s.trim().to_owned(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => return None,
    };
    (!s.is_empty()).then_some(s)
}

fn field(meta: &Map<String, Value>, key: &str) -> Option<String> {
    meta.get(key).and_then(text)
}

/// A list of scalars, skipping blanks and anything else.
fn list(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|items| items.iter().filter_map(text).collect())
        .unwrap_or_default()
}

/// A text given per locale (`en_US: ...`) or as one plain string. English is
/// `en_US`, then `en_GB`, then any locale; Portuguese is `pt_BR`, then `pt_PT`.
fn localized(v: Option<&Value>) -> LocalizedText {
    match v {
        Some(Value::Object(by_locale)) => {
            let get = |k: &str| by_locale.get(k).and_then(text);
            let en = get("en_US")
                .or_else(|| get("en_GB"))
                .or_else(|| by_locale.values().find_map(text))
                .unwrap_or_default();
            LocalizedText::new(en, get("pt_BR").or_else(|| get("pt_PT")))
        }
        Some(other) => LocalizedText::new(text(other).unwrap_or_default(), None),
        None => LocalizedText::default(),
    }
}

/// `index` with exactly one leading `/` (`panel`, `/panel` and `//panel` all
/// give `/panel`), so the page address never holds `//`; default `/`.
fn web_path(index: Option<String>) -> String {
    format!(
        "/{}",
        index.as_deref().unwrap_or_default().trim_start_matches('/')
    )
}

fn ports(service: &Value) -> impl Iterator<Item = &Value> {
    service
        .get("ports")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn first_published_port(service: &Value) -> Option<u16> {
    ports(service).find_map(published)
}

/// Host port of one Compose port entry: long form (`published: "8080"`) or
/// short form (`"8080:80"`, `"127.0.0.1:8080:80/tcp"`). Ranges and
/// container-only entries have no single host port.
fn published(port: &Value) -> Option<u16> {
    let host = match port {
        Value::Object(long) => long.get("published").and_then(text)?,
        Value::String(short) => {
            let spec = short.split('/').next().unwrap_or_default();
            let mut parts = spec.rsplit(':');
            parts.next()?; // container side
            parts.next()?.to_owned()
        }
        _ => return None,
    };
    host.parse::<u16>().ok().filter(|p| *p != 0)
}

/// Tag of the service image (`linuxserver/jellyfin:10.9` gives `10.9`).
fn image_tag(service: &Value) -> Option<String> {
    let image = service.get("image").and_then(Value::as_str)?;
    let name = image.split('@').next()?.rsplit('/').next()?;
    name.split_once(':')
        .map(|(_, tag)| tag.to_owned())
        .filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RDT: &str = include_str!("../../tests/fixtures/casaos/Apps/RDTClient/docker-compose.yml");
    const DISPATCHARR: &str = include_str!("../../tests/fixtures/casaos/Apps/dispatcharr/docker-compose.yml");
    const QUI: &str = include_str!("../../tests/fixtures/casaos/Apps/Qui/docker-compose.yml");
    const DUCKDNS: &str = include_str!("../../tests/fixtures/casaos/Apps/DuckDNS/docker-compose.yml");

    #[test]
    fn single_service_without_main() {
        let a = convert("RDTClient", RDT, "casaos").unwrap();
        assert_eq!(a.id.as_str(), "rdtclient");
        assert_eq!(a.source_app_id.as_deref(), Some("org.icewhale.rdtclient"));
        assert_eq!(a.name, "Real-Debrid Torrent Client");
        assert_eq!(a.main_service, "rdtclient");
        assert_eq!(a.web_port, Some(6500));
        assert_eq!(a.web_path, "/");
        assert_eq!(a.version, "2.0.136");
        assert_eq!(a.updated_at.as_deref(), Some("2026-05-30"));
        assert_eq!(a.architectures, ["amd64", "arm64"]);
        assert!(a.release_notes.en.starts_with("RDTClient v2.0.136"));
        assert_eq!(a.tagline.en, "");
        assert_eq!(a.developer, "");
        assert_eq!(a.screenshots.len(), 1);
        assert_eq!(a.thumbnail, None);
        assert_eq!(a.store_id, "casaos");
        assert_eq!(a.compose, RDT);
    }

    #[test]
    fn short_ports_and_plain_metadata() {
        let a = convert("dispatcharr", DISPATCHARR, "casaos").unwrap();
        assert_eq!(a.web_port, Some(9191));
        assert_eq!(a.category, "Media");
        assert_eq!(a.developer, "Dispatcharr");
        assert_eq!(a.tagline.en, "IPTV Stream Management and DVR");
        assert_eq!(a.tagline.pt_br, None);
        assert!(a.thumbnail.is_some());
    }

    #[test]
    fn multi_service_uses_main() {
        let a = convert("Qui", QUI, "casaos").unwrap();
        assert_eq!(a.main_service, "qui");
        assert_eq!(a.web_port, Some(7476));
        assert_eq!(a.screenshots.len(), 3);
        assert!(a.description.en.contains("qBittorrent"));
    }

    #[test]
    fn host_network_without_port_map() {
        let a = convert("DuckDNS", DUCKDNS, "casaos").unwrap();
        assert_eq!(a.web_port, None);
        assert_eq!(a.category, "Networking");
        assert_eq!(
            a.tagline.pt_br.as_deref(),
            Some("DNS dinâmico para seu domínio, suportando IPv4 e IPv6")
        );
        assert!(a.description.pt_br.is_some());
        assert_eq!(a.release_notes, LocalizedText::default());
    }

    #[test]
    fn rejects_broken_files() {
        assert!(
            convert("x", "services: [", "s")
                .unwrap_err()
                .contains("invalid YAML")
        );
        assert!(
            convert("x", "services: {a: {image: x}}", "s")
                .unwrap_err()
                .contains("x-casaos")
        );
        assert!(convert("x", "x-casaos: {}\nservices: {}", "s").is_err());
        let wrong_main = "services: {a: {image: x}}\nx-casaos: {main: b}";
        assert!(
            convert("x", wrong_main, "s")
                .unwrap_err()
                .contains("main service")
        );
        assert!(convert("...", "services: {a: {image: x}}\nx-casaos: {}", "s").is_err());
    }

    #[test]
    fn fills_gaps_from_the_compose_itself() {
        let yaml = "
services:
  db: {image: postgres:16}
  web:
    image: ghcr.io/acme/web:2.1@sha256:abc
    ports: ['127.0.0.1:8080:80/tcp', '9000-9010:9000-9010']
x-casaos:
  port_map: '8080'
  title: {de_DE: Netz, pt_PT: Rede}
  index: admin
  version: 3
";
        let a = convert("Acme Web", yaml, "s").unwrap();
        assert_eq!(a.id.as_str(), "acme-web");
        assert_eq!(a.main_service, "web");
        assert_eq!(a.name, "Netz");
        assert_eq!(a.web_path, "/admin");
        assert_eq!(a.web_scheme, WebScheme::Http);
        assert_eq!(a.version, "3");
        let no_version = yaml
            .replace("  version: 3\n", "")
            .replace("  port_map: '8080'\n", "");
        let b = convert("acme", &no_version, "s").unwrap();
        assert_eq!(b.main_service, "db");
        assert_eq!(b.version, "16");
        assert_eq!(b.web_port, None);
        let https = yaml.replace("  index: admin\n", "  index: //panel\n  scheme: https\n");
        let c = convert("acme", &https, "s").unwrap();
        assert_eq!((c.web_scheme, c.web_path.as_str()), (WebScheme::Https, "/panel"));
    }

    #[test]
    fn parses_port_forms() {
        let p = |v: Value| published(&v);
        assert_eq!(p(Value::from("8080:80")), Some(8080));
        assert_eq!(p(Value::from("0.0.0.0:53:53/udp")), Some(53));
        assert_eq!(p(Value::from("80")), None);
        assert_eq!(p(Value::from("1-2:1-2")), None);
        assert_eq!(
            p(serde_json::json!({"target": 80, "published": 8097})),
            Some(8097)
        );
        assert_eq!(p(serde_json::json!({"target": 80})), None);
        assert_eq!(p(Value::from(80)), None);
    }
}
