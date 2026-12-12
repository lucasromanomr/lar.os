//! Read-only service defaults for the settings screen. Keep values that can
//! hold credentials, including variable and label values, out of this view.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use super::ComposeFile;
use super::settings::bind_source;
use crate::apps::RestartPolicy;
use crate::apps::app_overrides::{is_env_name, is_label_key};

/// Safe, supported fields of one service before the user's overrides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceDefaults {
    /// Service in the original file.
    pub service: String,
    /// Original tag, including implicit `latest`, for editable images only.
    pub image_tag: Option<String>,
    /// A restart rule the runtime editor supports.
    pub restart: Option<RestartPolicy>,
    /// Literal size with its original unit.
    pub memory: Option<String>,
    /// Network category without names or interpolation expressions.
    pub network: ServiceNetwork,
    /// Variable names only.
    pub env: Vec<String>,
    /// Label keys only.
    pub labels: Vec<String>,
    /// Each bind's index in the app's folder list and its read-only flag.
    pub binds: Vec<(usize, bool)>,
}

/// How a service is connected before applying the app network preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceNetwork {
    /// Implicit project network.
    Default,
    /// Explicit list of networks.
    Custom,
    /// Direct host networking.
    Host,
    /// No networking.
    None,
    /// Docker's bridge.
    Bridge,
    /// Other explicit modes also prevent joining the shared network.
    OtherMode,
}

impl ComposeFile {
    /// Per-service defaults, referring to the folders in [Self::bind_sources].
    pub fn service_defaults(&self, binds: &[String]) -> Vec<ServiceDefaults> {
        let indices: BTreeMap<_, _> = binds.iter().enumerate().map(|(i, b)| (b.as_str(), i)).collect();
        self.services()
            .map(|(service, s)| ServiceDefaults {
                service: service.to_owned(),
                image_tag: super::image_tags::editable(s).map(|image| image.tag_or_latest().to_owned()),
                restart: s
                    .get("restart")
                    .and_then(Value::as_str)
                    .and_then(|p| RestartPolicy::parse(p).ok()),
                memory: s
                    .get("mem_limit")
                    .or_else(|| s.get("deploy")?.pointer("/resources/limits/memory"))
                    .and_then(memory),
                network: network(s),
                env: keys(s.get("environment"), is_env_name),
                labels: keys(s.get("labels"), is_label_key),
                binds: s
                    .get("volumes")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|v| Some((*indices.get(bind_source(v)?)?, read_only(v))))
                    .collect(),
            })
            .collect()
    }
}

fn network(s: &Map<String, Value>) -> ServiceNetwork {
    match s.get("network_mode").and_then(Value::as_str) {
        Some("host") => ServiceNetwork::Host,
        Some("none") => ServiceNetwork::None,
        Some("bridge") => ServiceNetwork::Bridge,
        _ if s.contains_key("network_mode") => ServiceNetwork::OtherMode,
        _ if s.contains_key("networks") => ServiceNetwork::Custom,
        _ => ServiceNetwork::Default,
    }
}

fn read_only(v: &Value) -> bool {
    if let Some(short) = v.as_str() {
        return short
            .split(':')
            .nth(2)
            .is_some_and(|flags| flags.split(',').any(|f| f == "ro"));
    }
    v.get("read_only").and_then(Value::as_bool) == Some(true)
}

fn memory(value: &Value) -> Option<String> {
    if let Some(bytes) = value.as_u64() {
        return Some(bytes.to_string());
    }
    let text = value.as_str()?.trim();
    let unit = text.trim_start_matches(|c: char| c.is_ascii_digit());
    let digits = text.len() - unit.len();
    if digits == 0 || digits > 20 || unit.len() > 2 {
        return None;
    }
    matches!(
        unit.to_ascii_lowercase().as_str(),
        "" | "b" | "k" | "kb" | "m" | "mb" | "g" | "gb"
    )
    .then(|| text.to_owned())
}

fn keys(section: Option<&Value>, valid: fn(&str) -> bool) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut names = Vec::new();
    let mut add = |name: &str| {
        if valid(name) && seen.insert(name.to_owned()) {
            names.push(name.to_owned());
        }
    };
    match section {
        Some(Value::Object(map)) => map.keys().for_each(|key| add(key)),
        Some(Value::Array(list)) => {
            for pair in list.iter().filter_map(Value::as_str) {
                add(pair.split_once('=').map_or(pair, |(name, _)| name));
            }
        }
        _ => {}
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_per_service_defaults_without_raw_values() {
        let file = ComposeFile::parse(
            "services:
  web:
    restart: unless-stopped
    deploy: {resources: {limits: {memory: 1GB}}}
    networks: [private-net]
    environment: ['MODE=private=1', 'MODE', 'PORT', 'bad-name=private']
    labels: {route: private, 'bad key': private}
    volumes: ['/private:/data:ro,z', 'named:/other']
  db:
    restart: private
    mem_limit: '${MEM:-private}'
    network_mode: 'container:private'
    volumes: [{type: bind, source: /private, target: /data, read_only: false}]
  proxy:
    mem_limit: 1024
    network_mode: none
",
        )
        .unwrap();
        let defaults = file.service_defaults(&file.bind_sources());
        assert!(!format!("{defaults:?}").contains("private"));
        assert_eq!(defaults[0].restart, Some(RestartPolicy::UnlessStopped));
        assert_eq!(defaults[0].memory.as_deref(), Some("1GB"));
        assert_eq!(defaults[0].network, ServiceNetwork::Custom);
        assert_eq!(defaults[0].env, ["MODE", "PORT"]);
        assert_eq!(defaults[0].labels, ["route"]);
        assert_eq!(defaults[0].binds, [(0, true)]);
        assert_eq!(defaults[1].binds, [(0, false)]);
        assert_eq!(defaults[1].memory, None);
        assert_eq!(defaults[1].network, ServiceNetwork::OtherMode);
        assert_eq!(defaults[2].memory.as_deref(), Some("1024"));
        assert_eq!(defaults[2].network, ServiceNetwork::None);
    }
}
