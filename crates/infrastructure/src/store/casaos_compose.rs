//! Reads one app of the CasaOS store format: a Docker Compose file whose
//! `x-casaos` block (top level) describes the app for the store.

use std::collections::BTreeMap;
use std::sync::Arc;

use lar_domain::apps::AppId;
use lar_domain::store::{Category, PortProtocol, ServicePort, StoreApp};
use serde::Deserialize;

/// Languages to show, best first; anything else is the last resort.
const LOCALES: [&str; 2] = ["pt_BR", "en_US"];

#[derive(Deserialize)]
struct Doc {
    name: Option<String>,
    #[serde(default)]
    services: BTreeMap<String, Service>,
    #[serde(rename = "x-casaos")]
    meta: Option<Meta>,
}

#[derive(Deserialize)]
struct Service {
    image: Option<String>,
    #[serde(default)]
    ports: Vec<PortSpec>,
}

/// A `ports:` entry: long form (`target`, `published`) or short (`"8080:80/udp"`).
#[derive(Deserialize)]
#[serde(untagged)]
enum PortSpec {
    Long {
        target: Scalar,
        published: Option<Scalar>,
        protocol: Option<String>,
    },
    Short(Scalar),
}

/// YAML lets numbers and strings stand for each other in compose files.
#[derive(Deserialize)]
#[serde(untagged)]
enum Scalar {
    Number(u64),
    Text(String),
}

impl Scalar {
    fn text(&self) -> String {
        match self {
            Self::Number(n) => n.to_string(),
            Self::Text(t) => t.trim().to_owned(),
        }
    }

    fn port(&self) -> Option<u16> {
        self.text().parse().ok().filter(|&p| p != 0)
    }
}

#[derive(Deserialize, Default)]
struct Meta {
    #[serde(default)]
    architectures: Vec<String>,
    main: Option<String>,
    author: Option<String>,
    developer: Option<String>,
    category: Option<String>,
    description: Option<Localized>,
    tagline: Option<Localized>,
    title: Option<Localized>,
    icon: Option<String>,
    #[serde(default)]
    screenshot_link: Vec<String>,
    index: Option<String>,
    port_map: Option<Scalar>,
}

/// Text per locale (`en_US: ...`), or one plain text.
#[derive(Deserialize)]
#[serde(untagged)]
enum Localized {
    Map(BTreeMap<String, Option<String>>),
    Plain(String),
}

impl Localized {
    fn pick(&self) -> Option<&str> {
        match self {
            Self::Plain(text) => Some(text.as_str()).filter(|t| !t.trim().is_empty()),
            Self::Map(map) => {
                let present = |k: &str| {
                    map.get(k)
                        .and_then(Option::as_deref)
                        .filter(|t| !t.trim().is_empty())
                };
                LOCALES
                    .iter()
                    .find_map(|l| present(l))
                    .or_else(|| map.keys().find_map(|k| present(k)))
            }
        }
    }
}

fn pick(text: Option<&Localized>) -> String {
    text.and_then(Localized::pick)
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// Converts the compose file of store folder `dir` into a [`StoreApp`]. The
/// error says why the app was left out of the catalog.
pub fn parse_app(dir: &str, compose: &str) -> Result<StoreApp, String> {
    let doc: Doc = serde_norway::from_str(compose).map_err(|e| format!("bad compose file: {e}"))?;
    let meta = doc.meta.unwrap_or_default();
    if doc.services.is_empty() {
        return Err("no services".into());
    }
    let id = AppId::parse(&doc.name.as_deref().unwrap_or(dir).to_lowercase()).map_err(|e| e.to_string())?;

    let main_service = meta
        .main
        .clone()
        .filter(|m| doc.services.contains_key(m))
        .or_else(|| doc.services.keys().next().cloned())
        .unwrap_or_default();
    let ports: Vec<ServicePort> = doc
        .services
        .iter()
        .flat_map(|(name, s)| s.ports.iter().filter_map(|p| published_port(name, p)))
        .collect();
    let web_port = meta
        .port_map
        .as_ref()
        .and_then(Scalar::port)
        .or_else(|| {
            ports
                .iter()
                .find(|p| p.service == main_service)
                .map(|p| p.published)
        })
        .or_else(|| ports.first().map(|p| p.published));
    let image = doc.services.get(&main_service).and_then(|s| s.image.as_deref());

    let title = pick(meta.title.as_ref());
    Ok(StoreApp {
        name: if title.is_empty() { dir.to_owned() } else { title },
        id,
        tagline: pick(meta.tagline.as_ref()),
        description: pick(meta.description.as_ref()),
        category: meta
            .category
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| "Others".into()),
        developer: meta.developer.or(meta.author).unwrap_or_default(),
        icon: meta.icon.unwrap_or_default(),
        screenshots: meta.screenshot_link,
        architectures: meta.architectures,
        web_path: web_path(meta.index.as_deref()),
        version: image.map(image_tag).unwrap_or_else(|| "latest".into()),
        main_service,
        web_port,
        ports,
        compose: Arc::from(compose),
    })
}

/// Host port a `ports:` entry publishes. Ranges and entries without a host
/// port publish nothing we can check.
// shortcut: port ranges ("8000-8010:8000-8010") are skipped; no app in the store uses them today.
fn published_port(service: &str, spec: &PortSpec) -> Option<ServicePort> {
    let (published, target, protocol) = match spec {
        PortSpec::Long {
            target,
            published,
            protocol,
        } => (published.as_ref()?.port()?, target.port()?, protocol.clone()),
        PortSpec::Short(Scalar::Number(_)) => return None,
        PortSpec::Short(Scalar::Text(text)) => {
            let (ports, protocol) = match text.split_once('/') {
                Some((ports, proto)) => (ports, Some(proto.to_owned())),
                None => (text.as_str(), None),
            };
            let parts: Vec<&str> = ports.rsplitn(3, ':').collect();
            let [target, published, ..] = parts.as_slice() else {
                return None;
            };
            (
                published.trim().parse().ok()?,
                target.trim().parse().ok()?,
                protocol,
            )
        }
    };
    let protocol = match protocol.as_deref().map(str::trim) {
        Some("udp") => PortProtocol::Udp,
        _ => PortProtocol::Tcp,
    };
    Some(ServicePort {
        service: service.to_owned(),
        published,
        target,
        protocol,
    })
}

fn web_path(index: Option<&str>) -> String {
    match index.map(str::trim).filter(|i| !i.is_empty()) {
        Some(i) if i.starts_with('/') => i.to_owned(),
        Some(i) => format!("/{i}"),
        None => "/".into(),
    }
}

/// `ghcr.io/org/app:v2.1@sha256:...` → `v2.1`; no tag → `latest`.
fn image_tag(image: &str) -> String {
    let name = image.split('@').next().unwrap_or(image);
    let last = name.rsplit('/').next().unwrap_or(name);
    last.split_once(':').map_or("latest", |(_, tag)| tag).to_owned()
}

#[derive(Deserialize)]
struct CategoryEntry {
    name: String,
    #[serde(default)]
    font: String,
    #[serde(default)]
    description: String,
}

/// Reads `category-list.json`.
pub fn parse_categories(json: &str) -> Result<Vec<Category>, String> {
    let entries: Vec<CategoryEntry> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    Ok(entries
        .into_iter()
        .map(|c| Category {
            name: c.name,
            icon: c.font,
            description: c.description,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/casaos-store");

    fn fixture(dir: &str) -> String {
        std::fs::read_to_string(format!("{FIXTURES}/Apps/{dir}/docker-compose.yml")).unwrap()
    }

    #[test]
    fn reads_a_single_service_app() {
        let app = parse_app("OpenSpeedTest", &fixture("OpenSpeedTest")).unwrap();
        assert_eq!(app.id.as_str(), "openspeedtest");
        assert_eq!(app.name, "OpenSpeedTest");
        assert_eq!(app.tagline, "Servidor de teste de velocidade de rede HTML5.");
        assert!(app.description.starts_with("Um aplicativo"));
        assert_eq!(app.category, "Networking");
        assert_eq!(app.developer, "OpenSpeedTest");
        assert!(app.supports("arm64"));
        assert_eq!(app.main_service, "openspeedtest");
        assert_eq!(app.web_port, Some(3004));
        assert_eq!(app.web_path, "/");
        assert_eq!(app.version, "v2.0.6");
        assert_eq!(app.screenshots.len(), 3);
        assert_eq!(
            app.ports,
            [ServicePort {
                service: "openspeedtest".into(),
                published: 3004,
                target: 3000,
                protocol: PortProtocol::Tcp,
            }]
        );
    }

    #[test]
    fn falls_back_to_english_and_reads_short_port_syntax() {
        let app = parse_app("Adminer", &fixture("Adminer")).unwrap();
        assert_eq!(app.id.as_str(), "adminer");
        assert_eq!(app.tagline, "Database management in a single PHP file");
        assert_eq!(app.developer, "Jakub Vrána");
        assert_eq!(app.web_port, Some(8080));
        assert_eq!(app.ports.len(), 1);
    }

    #[test]
    fn reads_long_ports_of_both_protocols() {
        let app = parse_app("Syncthing", &fixture("Syncthing")).unwrap();
        let published: Vec<_> = app.ports.iter().map(|p| (p.published, p.protocol)).collect();
        assert_eq!(
            published,
            [
                (8384, PortProtocol::Tcp),
                (22000, PortProtocol::Tcp),
                (22000, PortProtocol::Udp),
                (21027, PortProtocol::Udp)
            ]
        );
        assert_eq!(app.web_port, Some(8384));
    }

    #[test]
    fn picks_locales_in_order() {
        let map = |pairs: &[(&str, Option<&str>)]| {
            Localized::Map(
                pairs
                    .iter()
                    .map(|(k, v)| ((*k).into(), v.map(Into::into)))
                    .collect(),
            )
        };
        assert_eq!(
            map(&[("en_US", Some("hi")), ("pt_BR", Some("oi"))]).pick(),
            Some("oi")
        );
        assert_eq!(
            map(&[("en_US", Some("hi")), ("pt_BR", Some(" "))]).pick(),
            Some("hi")
        );
        assert_eq!(
            map(&[("de_DE", Some("hallo")), ("en_US", None)]).pick(),
            Some("hallo")
        );
        assert_eq!(Localized::Plain("x".into()).pick(), Some("x"));
    }

    #[test]
    fn short_ports_cover_ip_protocol_and_skip_unpublished() {
        let p = |s: &str| published_port("s", &PortSpec::Short(Scalar::Text(s.into())));
        let hit = p("127.0.0.1:53:5353/udp").unwrap();
        assert_eq!(
            (hit.published, hit.target, hit.protocol),
            (53, 5353, PortProtocol::Udp)
        );
        assert_eq!(p("8080:80").unwrap().published, 8080);
        assert!(p("80").is_none());
        assert!(p("8000-8010:8000-8010").is_none());
        assert!(published_port("s", &PortSpec::Short(Scalar::Number(80))).is_none());
    }

    #[test]
    fn image_tags() {
        assert_eq!(image_tag("ghcr.io/immich-app/immich-server:v2.7.2"), "v2.7.2");
        assert_eq!(image_tag("localhost:5000/app"), "latest");
        assert_eq!(image_tag("valkey/valkey:9@sha256:abc"), "9");
        assert_eq!(image_tag("nginx"), "latest");
    }

    #[test]
    fn rejects_broken_files_and_bad_ids() {
        assert!(parse_app("X", "services: [").is_err());
        assert!(parse_app("X", "name: x\n").is_err());
        assert!(parse_app("Bad Name", "services:\n  a:\n    image: a\n").is_err());
        let ok = parse_app(
            "Plain",
            "services:\n  a:\n    image: a:1\n    ports: ['9000:80']\n",
        )
        .unwrap();
        assert_eq!(
            (ok.name.as_str(), ok.category.as_str(), ok.web_port),
            ("Plain", "Others", Some(9000))
        );
    }

    #[test]
    fn reads_categories() {
        let json = std::fs::read_to_string(format!("{FIXTURES}/category-list.json")).unwrap();
        let categories = parse_categories(&json).unwrap();
        assert_eq!(categories[0].name, "Media");
        assert_eq!(categories[0].icon, "play-circle-outline");
    }
}
