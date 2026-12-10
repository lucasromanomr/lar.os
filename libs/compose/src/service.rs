//! One Compose service, collected field by field and written as YAML.

use serde_json::{Map, Value, json};

use crate::ConvertError;

/// The parts of a service a `docker run` command or a form can set.
#[derive(Debug, Default)]
pub(crate) struct Service {
    pub image: String,
    pub container_name: Option<String>,
    pub ports: Vec<String>,
    pub volumes: Vec<String>,
    pub named_volumes: Vec<String>,
    pub environment: Map<String, Value>,
    pub restart: Option<String>,
    pub network_mode: Option<String>,
    pub devices: Vec<String>,
    pub cap_add: Vec<String>,
    pub cap_drop: Vec<String>,
    pub privileged: bool,
    pub mem_limit: Option<String>,
    pub gpus: Option<Value>,
    pub read_only: bool,
    pub working_dir: Option<String>,
    pub entrypoint: Option<String>,
    pub command: Vec<String>,
    pub hostname: Option<String>,
    pub user: Option<String>,
    pub labels: Map<String, Value>,
    pub shm_size: Option<String>,
    pub extra_hosts: Vec<String>,
    pub dns: Vec<String>,
    pub tmpfs: Vec<String>,
    pub init: bool,
    pub security_opt: Vec<String>,
    pub group_add: Vec<String>,
    pub platform: Option<String>,
    pub stdin_open: bool,
    pub tty: bool,
}

impl Service {
    /// The Compose file with this service under `name`.
    pub(crate) fn to_yaml(&self, name: &str) -> Result<String, ConvertError> {
        let mut doc = Map::new();
        doc.insert("services".into(), json!({ name: self.to_value() }));
        if !self.named_volumes.is_empty() {
            let volumes = self.named_volumes.iter().map(|v| (v.clone(), json!({})));
            doc.insert("volumes".into(), Value::Object(volumes.collect()));
        }
        serde_saphyr::to_string(&Value::Object(doc))
            .map_err(|e| ConvertError::Invalid(format!("could not write the compose file: {e}")))
    }

    /// The service mapping, in the order people usually write it.
    fn to_value(&self) -> Value {
        let mut m = Map::new();
        put(&mut m, "image", Some(self.image.clone()));
        put(&mut m, "container_name", self.container_name.clone());
        put(&mut m, "platform", self.platform.clone());
        put(&mut m, "restart", self.restart.clone());
        put(&mut m, "network_mode", self.network_mode.clone());
        put(&mut m, "hostname", self.hostname.clone());
        put(&mut m, "user", self.user.clone());
        put(&mut m, "working_dir", self.working_dir.clone());
        put(&mut m, "entrypoint", self.entrypoint.clone());
        list(&mut m, "command", &self.command);
        list(&mut m, "ports", &self.ports);
        list(&mut m, "volumes", &self.volumes);
        map(&mut m, "environment", &self.environment);
        list(&mut m, "devices", &self.devices);
        list(&mut m, "cap_add", &self.cap_add);
        list(&mut m, "cap_drop", &self.cap_drop);
        list(&mut m, "group_add", &self.group_add);
        list(&mut m, "security_opt", &self.security_opt);
        list(&mut m, "extra_hosts", &self.extra_hosts);
        list(&mut m, "dns", &self.dns);
        list(&mut m, "tmpfs", &self.tmpfs);
        map(&mut m, "labels", &self.labels);
        put(&mut m, "mem_limit", self.mem_limit.clone());
        put(&mut m, "shm_size", self.shm_size.clone());
        flag(&mut m, "privileged", self.privileged);
        flag(&mut m, "read_only", self.read_only);
        flag(&mut m, "init", self.init);
        flag(&mut m, "stdin_open", self.stdin_open);
        flag(&mut m, "tty", self.tty);
        if let Some(gpus) = &self.gpus {
            let devices = json!({ "reservations": { "devices": [gpus] } });
            m.insert("deploy".into(), json!({ "resources": devices }));
        }
        Value::Object(m)
    }
}

fn put(m: &mut Map<String, Value>, key: &str, value: Option<String>) {
    if let Some(v) = value {
        m.insert(key.into(), Value::String(v));
    }
}

fn list(m: &mut Map<String, Value>, key: &str, values: &[String]) {
    if !values.is_empty() {
        m.insert(key.into(), values.iter().cloned().map(Value::String).collect());
    }
}

fn map(m: &mut Map<String, Value>, key: &str, values: &Map<String, Value>) {
    if !values.is_empty() {
        m.insert(key.into(), Value::Object(values.clone()));
    }
}

fn flag(m: &mut Map<String, Value>, key: &str, on: bool) {
    if on {
        m.insert(key.into(), Value::Bool(true));
    }
}

/// Whether `size` reads like `512m`, `1g` or `1073741824`.
pub(crate) fn is_size(size: &str) -> bool {
    let lower = size.to_ascii_lowercase();
    let body = lower
        .strip_suffix('b')
        .filter(|b| !b.is_empty())
        .unwrap_or(&lower);
    let digits = body.strip_suffix(['k', 'm', 'g']).unwrap_or(body);
    !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
}

/// Whether `name` is a valid Compose service or volume name.
pub(crate) fn is_name(name: &str) -> bool {
    name.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// A service name from an image reference: `lscr.io/linuxserver/plex:latest` → `plex`.
pub(crate) fn name_from_image(image: &str) -> String {
    let last = image.rsplit('/').next().unwrap_or(image);
    let base = last.split(['@', ':']).next().unwrap_or(last);
    let name: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let name = name.trim_matches('-');
    if name.is_empty() {
        "app".to_owned()
    } else {
        name.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        for ok in ["512m", "1g", "1G", "100", "512mb", "64k"] {
            assert!(is_size(ok), "{ok}");
        }
        for bad in ["", "m", "1.5g", "12x", "-1m", "b"] {
            assert!(!is_size(bad), "{bad}");
        }
    }

    #[test]
    fn names_from_images() {
        assert_eq!(name_from_image("lscr.io/linuxserver/plex:latest"), "plex");
        assert_eq!(name_from_image("nginx"), "nginx");
        assert_eq!(name_from_image("ghcr.io/a/b@sha256:abc"), "b");
        assert_eq!(name_from_image("registry:5000/x.y:1"), "x-y");
    }

    #[test]
    fn writes_only_set_fields_and_named_volumes() {
        let service = Service {
            image: "nginx".into(),
            ports: vec!["8080:80".into()],
            named_volumes: vec!["data".into()],
            volumes: vec!["data:/data".into()],
            privileged: true,
            ..Service::default()
        };
        let yaml = service.to_yaml("web").unwrap();
        let doc: Value = serde_saphyr::from_str(&yaml).unwrap();
        assert_eq!(
            doc,
            json!({
                "services": { "web": {
                    "image": "nginx", "ports": ["8080:80"], "volumes": ["data:/data"], "privileged": true
                }},
                "volumes": { "data": {} }
            })
        );
    }
}
