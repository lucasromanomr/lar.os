//! Turns an umbrelOS app's `docker-compose.yml` into one LarOS installs like
//! a CasaOS store file: the `app_proxy` service goes (LarOS publishes the web
//! port itself), umbrelOS's folders become `/DATA` paths, and container names
//! of the app's own services become service names. Pure: no I/O.

use serde_json::{Map, Value};

use super::casaos_app::{ports, published};
use super::casaos_meta::text;

/// The rewritten file, its web service and the host port of its page.
#[derive(Debug)]
pub(crate) struct Adapted {
    pub compose: String,
    pub main_service: String,
    pub web_port: Option<u16>,
}

/// Variables LarOS fills in at install, left as they are.
const LAR_VARS: [&str; 4] = ["AppID", "PUID", "PGID", "TZ"];

/// `id` is the app's umbrelOS id and `port` the host port its manifest asks for.
/// The error says why the app is left out of the store.
pub(crate) fn adapt(compose: &str, id: &str, port: Option<u16>) -> Result<Adapted, String> {
    let mut doc = first_document(compose)?;
    let services = doc
        .get_mut("services")
        .and_then(Value::as_object_mut)
        .ok_or("no services")?;
    let proxy = services.remove("app_proxy");
    if services.is_empty() {
        return Err("no services besides app_proxy".into());
    }
    let (host, app_port) = proxy.as_ref().map(proxy_target).unwrap_or_default();
    let main_service = host
        .as_deref()
        .and_then(|h| own_service(h, id, services))
        .or_else(|| services.keys().next().cloned())
        .ok_or("no services")?;
    let names: Vec<String> = services.keys().cloned().collect();
    for service in services.values_mut() {
        if let Some(fields) = service.as_object_mut() {
            fields.remove("hostname");
            fields.remove("container_name");
        }
    }
    let web_port = match (services.get_mut(&main_service), app_port) {
        (Some(main), Some(inner)) => Some(publish(main, port, inner)),
        _ => None,
    };
    rewrite_strings(&mut doc, id, &names)?;
    let compose = serde_saphyr::to_string(&doc).map_err(|_| "could not write the compose file".to_owned())?;
    Ok(Adapted {
        compose,
        main_service,
        web_port,
    })
}

/// The first non-empty document of a YAML file: umbrelOS files often open
/// and close with `---`, which makes an empty second document.
pub(super) fn first_document(yaml: &str) -> Result<Value, String> {
    let docs: Vec<Value> = serde_saphyr::from_multiple(yaml).map_err(|e| format!("invalid YAML: {e}"))?;
    docs.into_iter()
        .find(|d| !d.is_null())
        .ok_or_else(|| "empty YAML".to_owned())
}

/// `APP_HOST` and `APP_PORT` of the proxy service: where the web page is.
fn proxy_target(proxy: &Value) -> (Option<String>, Option<u16>) {
    let env = proxy.get("environment");
    let get = |key: &str| -> Option<String> {
        match env? {
            Value::Object(map) => map.get(key).and_then(text),
            Value::Array(items) => items.iter().filter_map(Value::as_str).find_map(|item| {
                let (k, v) = item.split_once('=')?;
                (k.trim() == key).then(|| v.trim().to_owned())
            }),
            _ => None,
        }
    };
    let port = get("APP_PORT")
        .and_then(|p| p.parse::<u16>().ok())
        .filter(|p| *p != 0);
    (get("APP_HOST"), port)
}

/// The service a container name of this app (`<id>_<service>_1`) points at.
fn own_service(container: &str, id: &str, services: &Map<String, Value>) -> Option<String> {
    services
        .keys()
        .find(|name| container_names(id, name).iter().any(|c| c == container))
        .cloned()
}

/// The names umbrelOS gives the first container of `service`.
fn container_names(id: &str, service: &str) -> [String; 2] {
    [format!("{id}_{service}_1"), format!("{id}-{service}-1")]
}

/// Makes the web page reachable and returns its host port: a port the service
/// already publishes for `inner`, `inner` itself on host networking, or a new
/// `<port>:<inner>` mapping (`port` defaults to `inner`).
fn publish(service: &mut Value, port: Option<u16>, inner: u16) -> u16 {
    if service.get("network_mode").and_then(Value::as_str) == Some("host") {
        return inner;
    }
    let existing = ports(service).find_map(|p| {
        let target = match p {
            Value::Object(long) => long.get("target").and_then(text),
            Value::String(short) => short.split('/').next()?.rsplit(':').next().map(str::to_owned),
            _ => None,
        };
        (target?.parse::<u16>().ok()? == inner)
            .then(|| published(p))
            .flatten()
    });
    if let Some(host) = existing {
        return host;
    }
    let host = port.unwrap_or(inner);
    if let Some(fields) = service.as_object_mut() {
        let list = fields.entry("ports").or_insert_with(|| Value::Array(Vec::new()));
        if let Value::Array(items) = list {
            items.push(Value::String(format!("{host}:{inner}")));
        }
    }
    host
}

fn rewrite_strings(value: &mut Value, id: &str, services: &[String]) -> Result<(), String> {
    match value {
        Value::String(s) => *s = rewrite(s, id, services)?,
        Value::Array(items) => {
            for item in items {
                rewrite_strings(item, id, services)?;
            }
        }
        Value::Object(fields) => {
            for item in fields.values_mut() {
                rewrite_strings(item, id, services)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// One string with umbrelOS's variables and container names replaced. A
/// variable LarOS cannot fill (the app's derived password, other apps'
/// addresses, Tor) leaves the app out rather than install it broken.
fn rewrite(s: &str, id: &str, services: &[String]) -> Result<String, String> {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        if let Some(tail) = after.strip_prefix('$') {
            out.push_str("$$");
            rest = tail;
            continue;
        }
        let (name, has_default, len) = variable(after);
        if name.is_empty() {
            out.push('$');
            rest = after;
            continue;
        }
        let whole = &rest[at..at + 1 + len];
        match name {
            "APP_DATA_DIR" => out.push_str("/DATA/AppData/$AppID"),
            "UMBREL_ROOT" => out.push_str("/DATA/umbrel"),
            n if LAR_VARS.contains(&n) || has_default => out.push_str(whole),
            n => return Err(format!("uses the umbrelOS variable {n}")),
        }
        rest = &after[len..];
    }
    out.push_str(rest);
    let mut text = out.replace("/DATA/umbrel/data/storage", "/DATA");
    if text.contains("/DATA/umbrel") {
        return Err("uses umbrelOS's own folders".into());
    }
    for service in services {
        for container in container_names(id, service) {
            text = text.replace(&container, service);
        }
    }
    Ok(text)
}

/// The variable at the start of `after` (just past a `$`): its name, whether
/// it has a default (`${X:-y}`), and how many bytes it takes.
fn variable(after: &str) -> (&str, bool, usize) {
    let name_len = |s: &str| {
        s.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(s.len())
    };
    if let Some(braced) = after.strip_prefix('{') {
        let Some(end) = braced.find('}') else {
            return ("", false, 0);
        };
        let body = &braced[..end];
        let name = &body[..name_len(body)];
        let has_default = body[name.len()..].starts_with([':', '-', '+', '?']);
        return (name, has_default, end + 2);
    }
    let n = name_len(after);
    (&after[..n], false, n)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELLO: &str = "---
version: \"3.7\"

services:
  app_proxy:
    environment:
      APP_HOST: sparkles-hello-world_server_1
      APP_PORT: 3000

  server:
    image: getumbrel/hello:1.0@sha256:abc
    hostname: ${DEVICE_HOSTNAME}
    user: \"1000:1000\"
    volumes:
      - ${APP_DATA_DIR}/data:/data
      - ${UMBREL_ROOT}/data/storage/downloads:/downloads
    environment:
      DB_HOST: sparkles-hello-world_db_1
      LEVEL: ${LOG_LEVEL:-info}
      PRICE: $$5
  db:
    image: postgres:16
---
";

    fn yaml(text: &str) -> Value {
        serde_saphyr::from_str(text).unwrap()
    }

    #[test]
    fn drops_the_proxy_and_publishes_the_web_port() {
        let a = adapt(HELLO, "sparkles-hello-world", Some(4000)).unwrap();
        assert_eq!(a.main_service, "server");
        assert_eq!(a.web_port, Some(4000));
        let doc = yaml(&a.compose);
        let services = doc["services"].as_object().unwrap();
        assert!(!services.contains_key("app_proxy"));
        let server = &services["server"];
        assert_eq!(server["ports"][0], "4000:3000");
        assert!(server.get("hostname").is_none());
        assert_eq!(server["volumes"][0], "/DATA/AppData/$AppID/data:/data");
        assert_eq!(server["volumes"][1], "/DATA/downloads:/downloads");
        assert_eq!(server["environment"]["DB_HOST"], "db");
        assert_eq!(server["environment"]["LEVEL"], "${LOG_LEVEL:-info}");
        assert_eq!(server["environment"]["PRICE"], "$$5");
    }

    #[test]
    fn renders_like_a_store_file_at_install() {
        use lar_domain::apps::{AppId, ComposeFile, InstallDefaults};
        let defaults = InstallDefaults {
            arch: "arm64".into(),
            puid: 1000,
            pgid: 1000,
            tz: "UTC".into(),
            files_root: "/srv/files".into(),
        };
        let a = adapt(HELLO, "sparkles-hello-world", Some(4000)).unwrap();
        let id = AppId::parse("hello").unwrap();
        let file = ComposeFile::render(&a.compose, &defaults.store_render(&id, Default::default())).unwrap();
        let ports: Vec<u16> = file.published_ports().iter().map(|p| p.published).collect();
        assert_eq!(ports, [4000]);
        let out = file.to_yaml().unwrap();
        assert!(out.contains("/srv/files/AppData/hello/data:/data"), "{out}");
        assert!(out.contains("/srv/files/downloads:/downloads"), "{out}");
    }

    #[test]
    fn reuses_a_published_port_and_host_networking() {
        let published = "services:\n  app_proxy:\n    environment: ['APP_HOST=x_web_1', 'APP_PORT=80']\n  web:\n    image: nginx\n    ports: ['8081:80']\n";
        let a = adapt(published, "x", Some(9000)).unwrap();
        assert_eq!(a.web_port, Some(8081));
        assert_eq!(
            yaml(&a.compose)["services"]["web"]["ports"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let host = "services:\n  app_proxy:\n    environment: {APP_HOST: x_web_1, APP_PORT: 8123}\n  web:\n    image: ha\n    network_mode: host\n";
        assert_eq!(adapt(host, "x", Some(8123)).unwrap().web_port, Some(8123));
    }

    #[test]
    fn apps_without_a_proxy_have_no_page() {
        let a = adapt("services:\n  worker:\n    image: busybox\n", "x", None).unwrap();
        assert_eq!((a.main_service.as_str(), a.web_port), ("worker", None));
    }

    #[test]
    fn leaves_out_apps_lar_cannot_fill_in() {
        for compose in [
            "services:\n  a:\n    image: x\n    environment: {PASS: $APP_PASSWORD}\n",
            "services:\n  a:\n    image: x\n    environment: {RPC: '${APP_BITCOIN_NODE_IP}'}\n",
            "services:\n  a:\n    image: x\n    volumes: ['${UMBREL_ROOT}/tor:/tor']\n",
            "services:\n  app_proxy:\n    environment: {APP_PORT: 1}\n",
            "services: [",
        ] {
            assert!(adapt(compose, "x", None).is_err(), "{compose}");
        }
    }
}
