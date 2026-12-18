//! Tools that only read.

use lar_mcp::Tool;
use serde_json::{Value, json};

use super::args::{Call, enc, opt_text, text, with_query};

pub(super) fn none() -> Value {
    json!({ "type": "object", "properties": {}, "additionalProperties": false })
}

pub(super) fn one(name: &str, about: &str) -> Value {
    json!({ "type": "object", "properties": { name: { "type": "string", "description": about } }, "required": [name] })
}

pub(super) const APP: &str = "The app id, as list_apps shows it";

/// The read tools.
pub fn tools() -> Vec<Tool> {
    let read = |name, title, about, schema| Tool::new(name, title, about, schema, true, false);
    let mut all = vec![
        read(
            "get_system_summary",
            "System summary",
            "Host name, uptime, load and memory.",
            none(),
        ),
        read(
            "get_system_metrics",
            "System metrics",
            "Current CPU, memory, disk and network use.",
            none(),
        ),
        read(
            "list_processes",
            "Processes",
            "Running processes with their CPU and memory use.",
            none(),
        ),
        read(
            "list_apps",
            "Installed apps",
            "Installed apps with their id, state (running or stopped) and web address.",
            none(),
        ),
        read(
            "get_app_logs",
            "App logs",
            "The latest log lines of an app's containers.",
            json!({
            "type": "object",
            "properties": { "app": { "type": "string", "description": APP },
                "lines": { "type": "integer", "minimum": 1, "maximum": 1000, "description": "How many lines, from the end (default 200)" } },
            "required": ["app"] }),
        ),
        read(
            "get_app_stats",
            "App resource use",
            "CPU, memory and network of one app.",
            one("app", APP),
        ),
        read(
            "list_app_updates",
            "App updates",
            "Installed apps that have a newer version.",
            none(),
        ),
        read(
            "list_app_jobs",
            "App jobs",
            "Recent and running installs, updates and removals.",
            none(),
        ),
        read(
            "search_store",
            "Search the Store",
            "Apps that can be installed, by text and category.",
            json!({
            "type": "object",
            "properties": { "query": { "type": "string" }, "category": { "type": "string" } } }),
        ),
        read(
            "get_store_app",
            "Store app",
            "Details of a Store app: description, ports, permissions.",
            one("id", "The Store app id"),
        ),
        read(
            "list_files",
            "List a folder",
            "Files and folders in a folder.",
            one("path", "Folder path relative to the files root; \"\" is the root"),
        ),
        read(
            "search_files",
            "Search files",
            "Files and folders whose name matches, below a folder.",
            json!({
            "type": "object",
            "properties": { "query": { "type": "string" }, "path": { "type": "string", "description": "Folder to search in; default the root" } },
            "required": ["query"] }),
        ),
        read(
            "list_disks",
            "Disks",
            "Disks and partitions, where they are mounted and how full.",
            none(),
        ),
        read(
            "get_network_status",
            "Network",
            "Connections, addresses and Wi-Fi.",
            none(),
        ),
    ];
    all.extend(super::manage_tools::reads());
    all
}

/// The REST call of read tool `name`, or `None` when it is not one of these.
pub fn request(name: &str, args: &Value) -> Option<Result<Call, String>> {
    let get = |uri: &str| Some(Ok(Call::get(uri.to_owned())));
    match name {
        "get_system_summary" => get("/api/v1/system/summary"),
        "get_system_metrics" => get("/api/v1/system/metrics"),
        "list_processes" => get("/api/v1/system/processes"),
        "list_apps" => get("/api/v1/apps"),
        "list_app_updates" => get("/api/v1/apps/updates"),
        "list_app_jobs" => get("/api/v1/apps/jobs"),
        "list_disks" => get("/api/v1/disks"),
        "get_network_status" => get("/api/v1/network/status"),
        "get_app_logs" => Some(text(args, "app").map(|app| {
            let lines = args
                .get("lines")
                .and_then(Value::as_u64)
                .unwrap_or(200)
                .clamp(1, 1000);
            Call::get(with_query(
                &format!("/api/v1/apps/{}/logs", enc(app)),
                &[("tail", Some(lines.to_string()))],
            ))
        })),
        "get_app_stats" => {
            Some(text(args, "app").map(|app| Call::get(format!("/api/v1/apps/{}/stats", enc(app)))))
        }
        "search_store" => Some(Ok(Call::get(with_query(
            "/api/v1/store/apps",
            &[
                ("q", opt_text(args, "query").map(str::to_owned)),
                ("category", opt_text(args, "category").map(str::to_owned)),
            ],
        )))),
        "get_store_app" => {
            Some(text(args, "id").map(|id| Call::get(format!("/api/v1/store/apps/{}", enc(id)))))
        }
        "list_files" => {
            let path = args.get("path").and_then(Value::as_str).unwrap_or("");
            Some(Ok(Call::get(with_query(
                "/api/v1/files/list",
                &[("path", Some(path.to_owned()))],
            ))))
        }
        "search_files" => Some(text(args, "query").map(|q| {
            Call::get(with_query(
                "/api/v1/files/search",
                &[
                    (
                        "path",
                        Some(args.get("path").and_then(Value::as_str).unwrap_or("").to_owned()),
                    ),
                    ("q", Some(q.to_owned())),
                ],
            ))
        })),
        _ => super::manage_tools::read(name, args),
    }
}
