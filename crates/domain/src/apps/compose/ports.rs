//! Published ports of a Compose service, in short (`"8080:80/tcp"`) or long
//! (`{target: 80, published: "8080"}`) form.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

/// Transport of a published port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortProtocol {
    Tcp,
    Udp,
}

impl PortProtocol {
    fn parse(text: &str) -> Self {
        if text.eq_ignore_ascii_case("udp") {
            Self::Udp
        } else {
            Self::Tcp
        }
    }
}

/// A host port a service publishes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServicePort {
    pub service: String,
    /// Port on the host.
    pub published: u16,
    /// Port inside the container.
    pub target: u16,
    pub protocol: PortProtocol,
}

/// Every single host port `service` publishes. Ranges and container-only ports
/// are skipped: they cannot clash in a way the LarOS can fix.
pub(super) fn published(service: &str, settings: &Map<String, Value>) -> Vec<ServicePort> {
    let Some(list) = settings.get("ports").and_then(Value::as_array) else {
        return vec![];
    };
    list.iter()
        .filter_map(|entry| match entry {
            Value::String(short) => parse_short(short),
            Value::Number(_) => None,
            Value::Object(long) => parse_long(long),
            _ => None,
        })
        .map(|(published, target, protocol)| ServicePort {
            service: service.to_owned(),
            published,
            target,
            protocol,
        })
        .collect()
}

/// `[ip:]published:target[/proto]` → its numbers.
fn parse_short(short: &str) -> Option<(u16, u16, PortProtocol)> {
    let (spec, proto) = short.split_once('/').unwrap_or((short, "tcp"));
    if spec.contains('[') {
        return None; // IPv6 address in the spec: rare, left alone.
    }
    let parts: Vec<&str> = spec.split(':').collect();
    let [.., published, target] = parts.as_slice() else {
        return None;
    };
    Some((
        published.trim().parse().ok()?,
        target.trim().parse().ok()?,
        PortProtocol::parse(proto),
    ))
}

fn parse_long(long: &Map<String, Value>) -> Option<(u16, u16, PortProtocol)> {
    let number = |key: &str| match long.get(key)? {
        Value::Number(n) => n.as_u64().and_then(|n| u16::try_from(n).ok()),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    };
    let proto = long.get("protocol").and_then(Value::as_str).unwrap_or("tcp");
    Some((
        number("published")?,
        number("target")?,
        PortProtocol::parse(proto),
    ))
}

/// Rewrites the published ports of `settings` that appear in `moves` (old → new).
pub(super) fn move_published(settings: &mut Map<String, Value>, moves: &BTreeMap<u16, u16>) {
    let Some(list) = settings.get_mut("ports").and_then(Value::as_array_mut) else {
        return;
    };
    for entry in list {
        match entry {
            Value::String(short) => {
                if let Some(moved) = move_short(short, moves) {
                    *short = moved;
                }
            }
            Value::Object(long) => {
                if let Some((published, _, _)) = parse_long(long)
                    && let Some(new) = moves.get(&published)
                {
                    long.insert("published".into(), Value::String(new.to_string()));
                }
            }
            _ => {}
        }
    }
}

fn move_short(short: &str, moves: &BTreeMap<u16, u16>) -> Option<String> {
    let (published, _, _) = parse_short(short)?;
    let new = moves.get(&published)?;
    let (spec, proto) = match short.split_once('/') {
        Some((spec, proto)) => (spec, Some(proto)),
        None => (short, None),
    };
    let mut parts: Vec<String> = spec.split(':').map(str::to_owned).collect();
    let at = parts.len() - 2;
    parts[at] = new.to_string();
    let joined = parts.join(":");
    Some(proto.map_or(joined.clone(), |p| format!("{joined}/{p}")))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn service(ports: Value) -> Map<String, Value> {
        json!({ "image": "x", "ports": ports })
            .as_object()
            .unwrap()
            .clone()
    }

    #[test]
    fn reads_short_and_long_ports() {
        let s = service(json!([
            "8080:80", "127.0.0.1:53:53/udp", "9000-9001:9000-9001", "3000",
            { "target": 8096, "published": "8097" }, { "target": 1, "published": 2, "protocol": "udp" }
        ]));
        let got: Vec<_> = published("web", &s)
            .iter()
            .map(|p| (p.published, p.target, p.protocol))
            .collect();
        assert_eq!(
            got,
            [
                (8080, 80, PortProtocol::Tcp),
                (53, 53, PortProtocol::Udp),
                (8097, 8096, PortProtocol::Tcp),
                (2, 1, PortProtocol::Udp)
            ]
        );
    }

    #[test]
    fn moves_published_ports_in_both_forms() {
        let mut s = service(
            json!(["8080:80", "127.0.0.1:8080:81/udp", "9000:90", { "target": 8096, "published": 8080 }]),
        );
        move_published(&mut s, &BTreeMap::from([(8080, 18080)]));
        assert_eq!(
            s["ports"],
            json!(["18080:80", "127.0.0.1:18080:81/udp", "9000:90", { "target": 8096, "published": "18080" }])
        );
    }
}
