//! Gives a service the server's GPU.

use serde_json::{Map, Value, json};

use crate::apps::GpuDevices;

/// Adds the device nodes (and their groups) or the NVIDIA reservation to `s`,
/// keeping what the service already had.
pub(super) fn give_gpu(s: &mut Map<String, Value>, gpu: &GpuDevices) {
    for node in gpu.nodes() {
        add_unique(s, "devices", json!(format!("{node}:{node}")));
    }
    for gid in &gpu.groups {
        add_unique(s, "group_add", json!(gid.to_string()));
    }
    if gpu.nvidia {
        let nvidia = json!({ "driver": "nvidia", "count": "all", "capabilities": ["gpu"] });
        let reservations = s
            .entry("deploy")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .map(|d| d.entry("resources").or_insert_with(|| json!({})))
            .and_then(Value::as_object_mut)
            .map(|r| r.entry("reservations").or_insert_with(|| json!({})))
            .and_then(Value::as_object_mut);
        if let Some(reservations) = reservations {
            let devices = reservations.entry("devices").or_insert_with(|| json!([]));
            if let Some(list) = devices.as_array_mut()
                && !list.iter().any(|d| d.get("driver") == Some(&json!("nvidia")))
            {
                list.push(nvidia);
            }
        }
    }
}

/// Appends `value` to the list `key` unless it is there already.
fn add_unique(s: &mut Map<String, Value>, key: &str, value: Value) {
    if let Some(list) = s.entry(key).or_insert_with(|| json!([])).as_array_mut()
        && !list.contains(&value)
    {
        list.push(value);
    }
}
