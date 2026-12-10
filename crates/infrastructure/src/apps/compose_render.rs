//! Turns a store compose file into the one Lar runs.

use std::collections::BTreeMap;

use lar_domain::DomainError;
use lar_domain::apps::RenderSettings;
use serde_norway::{Mapping, Value};

/// Root of host paths in store compose files (CasaOS keeps everything under `/DATA`).
const STORE_DATA_ROOT: &str = "/DATA";

/// Fills in `settings.vars`, moves `/DATA` host paths of volumes under
/// `data_root` and swaps published ports as `settings.ports` says.
pub fn render(compose: &str, settings: &RenderSettings, data_root: &str) -> Result<String, DomainError> {
    let text = substitute(compose, &settings.vars);
    let mut doc: Value = serde_norway::from_str(&text)
        .map_err(|e| DomainError::Invalid(format!("the app's compose file is broken: {e}")))?;
    if let Some(services) = doc.get_mut("services").and_then(Value::as_mapping_mut) {
        for service in services.values_mut().filter_map(Value::as_mapping_mut) {
            rewrite_service(service, &settings.ports, data_root);
        }
    }
    serde_norway::to_string(&doc).map_err(|e| DomainError::external("compose file", e))
}

/// Replaces `$Name` and `${Name}` for the given names only, so Compose still
/// sees every other variable. `$$` is Compose's escaped dollar and stays.
fn substitute(text: &str, vars: &[(String, String)]) -> String {
    let lookup = |name: &str| {
        vars.iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.replace('$', "$$"))
    };
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        if let Some(tail) = after.strip_prefix('$') {
            out.push_str("$$");
            rest = tail;
        } else if let Some(braced) = after.strip_prefix('{')
            && let Some(end) = braced.find('}')
            && let Some(value) = lookup(&braced[..end])
        {
            out.push_str(&value);
            rest = &braced[end + 1..];
        } else {
            let len = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(after.len());
            match lookup(&after[..len]).filter(|_| len > 0) {
                Some(value) => {
                    out.push_str(&value);
                    rest = &after[len..];
                }
                None => {
                    out.push('$');
                    rest = after;
                }
            }
        }
    }
    out.push_str(rest);
    out
}

fn rewrite_service(service: &mut Mapping, ports: &BTreeMap<u16, u16>, data_root: &str) {
    if let Some(volumes) = service.get_mut("volumes").and_then(Value::as_sequence_mut) {
        for volume in volumes {
            match volume {
                Value::String(short) => {
                    let (host, container) = short.split_once(':').unwrap_or((short.as_str(), ""));
                    if let Some(moved) = move_data_path(host, data_root) {
                        *short = if container.is_empty() {
                            moved
                        } else {
                            format!("{moved}:{container}")
                        };
                    }
                }
                Value::Mapping(long) => {
                    if let Some(Value::String(source)) = long.get_mut("source")
                        && let Some(moved) = move_data_path(source, data_root)
                    {
                        *source = moved;
                    }
                }
                _ => {}
            }
        }
    }
    if ports.is_empty() {
        return;
    }
    if let Some(list) = service.get_mut("ports").and_then(Value::as_sequence_mut) {
        for port in list {
            match port {
                Value::String(short) => {
                    if let Some(moved) = move_short_port(short, ports) {
                        *short = moved;
                    }
                }
                Value::Mapping(long) => {
                    let published = long.get("published").and_then(|p| match p {
                        Value::Number(n) => n.as_u64().and_then(|n| u16::try_from(n).ok()),
                        Value::String(s) => s.trim().parse().ok(),
                        _ => None,
                    });
                    if let Some(new) = published.and_then(|p| ports.get(&p)) {
                        long.insert("published".into(), Value::String(new.to_string()));
                    }
                }
                _ => {}
            }
        }
    }
}

/// `/DATA/AppData/x` → `<data_root>/AppData/x`; other paths are left alone.
fn move_data_path(host: &str, data_root: &str) -> Option<String> {
    let rest = host.strip_prefix(STORE_DATA_ROOT)?;
    (rest.is_empty() || rest.starts_with('/')).then(|| format!("{}{rest}", data_root.trim_end_matches('/')))
}

/// `[ip:]published:target[/proto]` with a new published port, if it moves.
fn move_short_port(short: &str, ports: &BTreeMap<u16, u16>) -> Option<String> {
    let (spec, proto) = match short.split_once('/') {
        Some((spec, proto)) => (spec, Some(proto)),
        None => (short, None),
    };
    let mut parts: Vec<&str> = spec.split(':').collect();
    if parts.len() < 2 || spec.contains('[') {
        return None;
    }
    let at = parts.len() - 2;
    let new = ports.get(&parts[at].trim().parse::<u16>().ok()?)?.to_string();
    parts[at] = &new;
    let joined = parts.join(":");
    Some(match proto {
        Some(proto) => format!("{joined}/{proto}"),
        None => joined,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn vars() -> Vec<(String, String)> {
        vec![
            ("AppID".into(), "syncthing".into()),
            ("PUID".into(), "1000".into()),
        ]
    }

    #[test]
    fn substitutes_known_variables_only() {
        let out = substitute(
            "a=$AppID b=${AppID}/x c=$PUIDX d=$$AppID e=${OTHER} f=$ g=${PUID}",
            &vars(),
        );
        assert_eq!(
            out,
            "a=syncthing b=syncthing/x c=$PUIDX d=$$AppID e=${OTHER} f=$ g=1000"
        );
    }

    #[test]
    fn substituted_dollars_are_escaped_for_compose() {
        let vars = vec![("TZ".into(), "a$b".into())];
        assert_eq!(substitute("$TZ", &vars), "a$$b");
    }

    #[test]
    fn moves_only_data_paths() {
        assert_eq!(
            move_data_path("/DATA", "/srv/files/").as_deref(),
            Some("/srv/files")
        );
        assert_eq!(
            move_data_path("/DATA/AppData/x", "/srv/files").as_deref(),
            Some("/srv/files/AppData/x")
        );
        assert_eq!(move_data_path("/DATAX/y", "/srv"), None);
        assert_eq!(move_data_path("/etc/localtime", "/srv"), None);
    }

    #[test]
    fn moves_short_ports() {
        let ports = BTreeMap::from([(8080, 9090)]);
        assert_eq!(move_short_port("8080:80", &ports).as_deref(), Some("9090:80"));
        assert_eq!(
            move_short_port("127.0.0.1:8080:80/udp", &ports).as_deref(),
            Some("127.0.0.1:9090:80/udp")
        );
        assert_eq!(move_short_port("8081:80", &ports), None);
        assert_eq!(move_short_port("80", &ports), None);
    }

    #[test]
    fn renders_a_store_file() {
        let compose = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/casaos-store/Apps/Syncthing/docker-compose.yml"
        ))
        .unwrap();
        let settings = RenderSettings {
            vars: vec![
                ("AppID".into(), "syncthing".into()),
                ("PUID".into(), "1000".into()),
                ("PGID".into(), "1000".into()),
                ("TZ".into(), "America/Sao_Paulo".into()),
            ],
            ports: BTreeMap::from([(8384, 18384)]),
        };
        let out = render(&compose, &settings, "/srv/files").unwrap();
        let doc: Value = serde_norway::from_str(&out).unwrap();
        let svc = &doc["services"]["syncthing"];
        assert_eq!(svc["environment"]["TZ"], Value::from("America/Sao_Paulo"));
        assert_eq!(svc["environment"]["PUID"], Value::from(1000));
        assert_eq!(
            svc["volumes"][0]["source"],
            Value::from("/srv/files/AppData/syncthing/config")
        );
        assert_eq!(svc["volumes"][0]["target"], Value::from("/config"));
        assert_eq!(svc["volumes"][1]["source"], Value::from("/srv/files"));
        assert_eq!(svc["volumes"][1]["target"], Value::from("/DATA"));
        assert_eq!(svc["ports"][0]["published"], Value::from("18384"));
        assert_eq!(svc["ports"][1]["published"], Value::from("22000"));
        assert!(!out.contains("$AppID"));
    }

    #[test]
    fn renders_short_volume_and_port_syntax() {
        let compose = "services:\n  web:\n    image: x\n    ports: ['8080:80']\n    volumes:\n      - /DATA/AppData/$AppID:/data:ro\n      - /etc/localtime:/etc/localtime:ro\n";
        let settings = RenderSettings {
            vars: vars(),
            ports: BTreeMap::from([(8080, 8081)]),
        };
        let out = render(compose, &settings, "/srv").unwrap();
        let doc: Value = serde_norway::from_str(&out).unwrap();
        let web = &doc["services"]["web"];
        assert_eq!(web["ports"][0], Value::from("8081:80"));
        assert_eq!(web["volumes"][0], Value::from("/srv/AppData/syncthing:/data:ro"));
        assert_eq!(web["volumes"][1], Value::from("/etc/localtime:/etc/localtime:ro"));
    }

    #[test]
    fn broken_files_are_invalid() {
        let settings = RenderSettings {
            vars: vec![],
            ports: BTreeMap::new(),
        };
        assert!(matches!(
            render("services: [", &settings, "/srv"),
            Err(DomainError::Invalid(_))
        ));
    }
}
