//! Compose settings that reach the host or other containers without looking
//! like a plain bind mount: variables Compose expands later, `~`, volume
//! drivers, other containers' namespaces, files read from outside the app
//! folder, image builds and runtimes.

use serde_json::{Map, Value};

use super::super::ComposeFile;

/// What a service reaches: host paths to judge one by one, labels that are
/// system access as they stand, and options that loosen the kernel's guard.
#[derive(Default)]
pub(super) struct Reach<'a> {
    pub paths: Vec<&'a str>,
    pub system: Vec<String>,
    pub security: Vec<String>,
}

/// Keys whose `container:<name>` value joins another container's namespace.
const JOINABLE: [&str; 6] = ["network_mode", "pid", "ipc", "uts", "userns_mode", "cgroup"];

/// Everything service `s` of `file` reaches beyond its own container.
pub(super) fn of_service<'a>(file: &'a ComposeFile, s: &'a Map<String, Value>) -> Reach<'a> {
    let mut r = Reach::default();
    for v in list(s, "volumes") {
        mount(&mut r, file, v);
    }
    for other in list(s, "volumes_from").filter_map(Value::as_str) {
        r.system.push(format!("volumes_from:{other}"));
    }
    for key in JOINABLE {
        if let Some(target) = text(s, key).filter(|v| v.starts_with("container:")) {
            r.system.push(format!("{key}:{target}"));
        }
    }
    let env_files = match s.get("env_file") {
        Some(Value::String(one)) => vec![one.as_str()],
        _ => list(s, "env_file")
            .filter_map(|e| e.as_str().or_else(|| text(e.as_object()?, "path")))
            .collect(),
    };
    r.system.extend(
        env_files
            .into_iter()
            .filter(|p| outside_app(p))
            .map(str::to_owned),
    );
    if let Some(build) = s.get("build") {
        let context = build.as_str().or_else(|| text(build.as_object()?, "context"));
        r.system.push(format!("build:{}", context.unwrap_or(".")));
    }
    if let Some(runtime) = text(s, "runtime") {
        r.system.push(format!("runtime:{runtime}"));
    }
    if s.contains_key("sysctls") {
        r.security.push("sysctls".into());
    }
    if let Some(parent) = text(s, "cgroup_parent") {
        r.security.push(format!("cgroup_parent:{parent}"));
    }
    r
}

/// Files of top-level `configs` and `secrets` read from outside the app folder.
pub(super) fn outside_files(file: &ComposeFile) -> impl Iterator<Item = String> {
    ["configs", "secrets"]
        .into_iter()
        .filter_map(|key| file.section(key))
        .flat_map(Map::values)
        .filter_map(|entry| text(entry.as_object()?, "file"))
        .filter(|p| outside_app(p))
        .map(str::to_owned)
}

/// One `volumes` entry, in short (`a:/b`) or long (`{source: a}`) form.
fn mount<'a>(r: &mut Reach<'a>, file: &'a ComposeFile, v: &'a Value) {
    let (source, bind) = match v {
        Value::String(short) => (Some(short_source(short)), false),
        Value::Object(long) => (text(long, "source"), text(long, "type") == Some("bind")),
        _ => (None, false),
    };
    let Some(source) = source.filter(|s| !s.is_empty()) else {
        return;
    };
    if unknown_path(source) {
        r.system.push(source.to_owned());
    } else if bind || source.starts_with('/') || source.starts_with('.') {
        r.paths.push(source);
    } else if let Some(label) = file.section("volumes").and_then(|all| driven_volume(all, source)) {
        r.system.push(label);
    }
}

/// Source of a short-form mount: up to the first `:` outside `${...}`, so
/// `${X:-/}:/host` keeps its whole variable.
fn short_source(entry: &str) -> &str {
    let mut depth = 0usize;
    for (i, c) in entry.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => return &entry[..i],
            _ => {}
        }
    }
    entry
}

/// A named volume Docker backs with something other than its own storage:
/// driver options (a bind of `device`), another driver, or a volume made
/// outside this app. Named by its `device`, else `volume:<name>`.
fn driven_volume(all: &Map<String, Value>, name: &str) -> Option<String> {
    let def = all.get(name)?.as_object()?;
    let other_driver = text(def, "driver").is_some_and(|d| d != "local");
    let external = def
        .get("external")
        .is_some_and(|e| e != &Value::Bool(false) && !e.is_null());
    if !(def.contains_key("driver_opts") || other_driver || external) {
        return None;
    }
    let device = def
        .get("driver_opts")
        .and_then(Value::as_object)
        .and_then(|o| text(o, "device"));
    Some(device.map_or_else(|| format!("volume:{name}"), str::to_owned))
}

/// A path Compose fills in later (`$HOME`, `${X:-/}`) or from the home
/// folder (`~`), so it could be anything on the server. `$$` is a literal `$`.
fn unknown_path(path: &str) -> bool {
    path.starts_with('~') || path.replace("$$", "").contains('$')
}

/// A file path that may lie outside the app folder: absolute, unknown or
/// climbing with `..`. Relative paths stay in the folder Compose runs in.
fn outside_app(path: &str) -> bool {
    path.starts_with('/') || unknown_path(path) || path.split(['/', '\\']).any(|p| p == "..")
}

fn text<'a>(s: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    s.get(key).and_then(Value::as_str)
}

fn list<'a>(s: &'a Map<String, Value>, key: &str) -> impl Iterator<Item = &'a Value> {
    s.get(key).and_then(Value::as_array).into_iter().flatten()
}
