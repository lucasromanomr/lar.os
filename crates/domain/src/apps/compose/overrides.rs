//! Writes the user's ports, variables, folders and labels into a Compose file.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

use super::ComposeFile;
use super::ports::{parse_long, parse_short, with_published};
use crate::apps::{AppOverrides, PortOverride};

impl ComposeFile {
    /// Adds `o` to the services it names; services it does not name are left alone.
    pub(super) fn apply_overrides(&mut self, o: &AppOverrides) {
        for (name, s) in self.services_mut() {
            for p in o.ports.iter().filter(|p| &p.service == name) {
                set_port(s, p);
            }
            for e in o.env.iter().filter(|e| &e.service == name) {
                set_pair(s, "environment", &e.name, &e.value);
            }
            for l in o.labels.iter().filter(|l| &l.service == name) {
                set_pair(s, "labels", &l.key, &l.value);
            }
            for v in o.volumes.iter().filter(|v| &v.service == name) {
                let mount = json!({
                    "type": "bind",
                    "source": escape(&v.host_path),
                    "target": escape(&v.container_path),
                    "read_only": v.read_only,
                });
                if let Some(volumes) = list(s, "volumes") {
                    volumes.push(mount);
                }
            }
        }
    }

    /// A host port published twice for the same protocol, which Docker refuses.
    pub fn clashing_port(&self) -> Option<u16> {
        let mut seen = BTreeSet::new();
        self.published_ports()
            .into_iter()
            .find(|p| !seen.insert((p.published, p.protocol)))
            .map(|p| p.published)
    }
}

/// Compose expands `$NAME` in the file; the user's text is meant literally.
fn escape(text: &str) -> String {
    text.replace('$', "$$")
}

/// The `key` list of a service, made one when missing or not a list.
fn list<'a>(s: &'a mut Map<String, Value>, key: &str) -> Option<&'a mut Vec<Value>> {
    if !s.get(key).is_some_and(Value::is_array) {
        s.insert(key.into(), json!([]));
    }
    s.get_mut(key).and_then(Value::as_array_mut)
}

/// Moves the published port of `p`'s container port, or publishes it.
fn set_port(s: &mut Map<String, Value>, p: &PortOverride) {
    let same = |found: Option<(u16, u16, crate::apps::PortProtocol)>| {
        found.is_some_and(|(_, t, proto)| t == p.container_port && proto == p.protocol)
    };
    let mut found = false;
    for entry in list(s, "ports").into_iter().flatten() {
        match entry {
            Value::String(short) if same(parse_short(short)) => {
                *short = with_published(short, p.host_port);
                found = true;
            }
            Value::Object(long) if same(parse_long(long)) => {
                long.insert("published".into(), json!(p.host_port.to_string()));
                found = true;
            }
            _ => {}
        }
    }
    if !found {
        let short = format!("{}:{}/{}", p.host_port, p.container_port, p.protocol.as_str());
        if let Some(ports) = list(s, "ports") {
            ports.push(json!(short));
        }
    }
}

/// Sets `key` in a map-or-list section (`environment`, `labels`).
fn set_pair(s: &mut Map<String, Value>, section: &str, key: &str, value: &str) {
    let value = escape(value);
    match s.entry(section).or_insert_with(|| json!({})) {
        Value::Object(map) => {
            map.insert(key.into(), json!(value));
        }
        Value::Array(items) => {
            let prefix = format!("{key}=");
            items.retain(|i| i.as_str().is_none_or(|t| t != key && !t.starts_with(&prefix)));
            items.push(json!(format!("{key}={value}")));
        }
        other => *other = json!({ key: value }),
    }
}
