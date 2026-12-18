//! Applies an app's settings to its Compose file. The result is what runs;
//! the original stays untouched so a setting turned off leaves no trace.

use serde_json::{Map, Value, json};

use super::ComposeFile;
use crate::apps::{AppNetwork, AppSettings, GpuDevices, GpuMode, ImagePolicy, ImageRef, SHARED_NETWORK};

impl ComposeFile {
    /// Host paths of every bind mount, in file order, without repeats.
    pub fn bind_sources(&self) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for (_, s) in self.services() {
            for v in s.get("volumes").and_then(Value::as_array).into_iter().flatten() {
                if let Some(src) = bind_source(v).filter(|src| !found.iter().any(|f| f == src)) {
                    found.push(src.to_owned());
                }
            }
        }
        found
    }

    /// A copy with `settings` applied to every service; `gpu` is what the
    /// server has, used when the app's GPU mode is `Auto`.
    // shortcut: restart, memory, network and GPU apply to all services alike;
    // a per-service choice can come if an app needs it.
    pub fn with_settings(&self, settings: &AppSettings, gpu: &GpuDevices) -> Self {
        let mut file = self.with_image_tags(&settings.overrides.image_tags).into_owned();
        file.apply_overrides(&settings.overrides);
        for (name, s) in file.services_mut() {
            pin(name, s, &settings.image_policy);
            if let Some(policy) = settings.restart {
                s.insert("restart".into(), json!(policy.as_str()));
            }
            if let Some(mib) = settings.memory_mib {
                s.insert("mem_limit".into(), json!(format!("{mib}m")));
                drop_deploy_memory(s);
            }
            read_only(s, &settings.read_only);
            match settings.network {
                AppNetwork::Default => {}
                AppNetwork::Host => {
                    s.insert("network_mode".into(), json!("host"));
                    s.remove("ports");
                    s.remove("networks");
                }
                AppNetwork::Shared => join_shared(s),
            }
            if settings.gpu == GpuMode::Auto {
                super::gpu::give_gpu(s, gpu);
            }
        }
        if settings.network == AppNetwork::Shared
            && let Some(root) = file.0.as_object_mut()
        {
            let networks = root.entry("networks").or_insert_with(|| json!({}));
            if let Some(networks) = networks.as_object_mut() {
                networks.insert(
                    SHARED_NETWORK.into(),
                    json!({ "external": true, "name": SHARED_NETWORK }),
                );
            }
        }
        file
    }
}

/// Runs the pinned build: `image: repo:tag` becomes `image: repo@sha256:…`.
/// Following the tag again only needs the original file rendered once more.
fn pin(service: &str, s: &mut Map<String, Value>, policy: &ImagePolicy) {
    let Some(base) = s.get("image").and_then(Value::as_str).map(ImageRef::parse) else {
        return;
    };
    if let Some(digest) = policy.pin_for(service, &base).and_then(|p| p.digest.as_ref()) {
        s.insert("image".into(), json!(format!("{}@{digest}", base.repository)));
    }
}

pub(super) fn bind_source(volume: &Value) -> Option<&str> {
    let src = match volume {
        Value::String(short) => short.split(':').next(),
        Value::Object(long) if long.get("type").and_then(Value::as_str) == Some("bind") => {
            long.get("source").and_then(Value::as_str)
        }
        _ => None,
    }?;
    src.starts_with('/').then_some(src)
}

/// Compose refuses a `mem_limit` that disagrees with `deploy.resources.limits.memory`.
fn drop_deploy_memory(s: &mut Map<String, Value>) {
    if let Some(limits) = s
        .get_mut("deploy")
        .and_then(|d| d.get_mut("resources"))
        .and_then(|r| r.get_mut("limits"))
        .and_then(Value::as_object_mut)
    {
        limits.remove("memory");
    }
}

/// Marks the binds whose host path is in `paths` read only.
fn read_only(s: &mut Map<String, Value>, paths: &[String]) {
    let Some(volumes) = s.get_mut("volumes").and_then(Value::as_array_mut) else {
        return;
    };
    for v in volumes {
        if !bind_source(v).is_some_and(|src| paths.iter().any(|p| p == src)) {
            continue;
        }
        match v {
            Value::String(short) => *short = with_ro(short),
            Value::Object(long) => {
                long.insert("read_only".into(), Value::Bool(true));
            }
            _ => {}
        }
    }
}

/// `/a:/b` → `/a:/b:ro`; `/a:/b:rw,z` → `/a:/b:ro,z`.
fn with_ro(short: &str) -> String {
    let parts: Vec<&str> = short.splitn(3, ':').collect();
    match parts.as_slice() {
        [src, dst] => format!("{src}:{dst}:ro"),
        [src, dst, opts] => {
            let mut opts: Vec<&str> = opts.split(',').filter(|o| *o != "rw" && *o != "ro").collect();
            opts.insert(0, "ro");
            format!("{src}:{dst}:{}", opts.join(","))
        }
        _ => short.to_owned(),
    }
}

/// Adds the shared network next to the ones the service already uses
/// (`default` when it named none). Services on another network mode are left alone.
fn join_shared(s: &mut Map<String, Value>) {
    if s.contains_key("network_mode") {
        return;
    }
    match s.entry("networks").or_insert_with(|| json!(["default"])) {
        Value::Array(list) => {
            if !list.iter().any(|n| n == SHARED_NETWORK) {
                list.push(json!(SHARED_NETWORK));
            }
        }
        Value::Object(map) => {
            map.entry(SHARED_NETWORK).or_insert_with(|| json!({}));
        }
        _ => {}
    }
}
