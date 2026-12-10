//! What an app may do on the machine, read from its compose file before it is
//! installed so the user can decide with the facts in front of them.

use serde_json::{Map, Value};

use super::ComposeFile;

/// Powers an app asks for beyond an ordinary isolated container.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Permissions {
    /// Shares the server's network stack (`network_mode: host`).
    pub host_network: bool,
    /// Runs with every kernel capability (`privileged: true`).
    pub privileged: bool,
    /// Shares one of the server's namespaces: processes (`pid: host`), shared
    /// memory (`ipc: host`), host name (`uts: host`), users (`userns_mode: host`)
    /// or control groups (`cgroup: host`).
    pub host_processes: bool,
    /// Can control Docker itself, and with it the whole server.
    pub docker_socket: bool,
    /// Hardware it reaches (`/dev/dri`, `/dev/ttyUSB0`...), including device
    /// rules (`device_cgroup_rules`).
    pub devices: Vec<String>,
    /// Extra kernel capabilities (`NET_ADMIN`...).
    pub capabilities: Vec<String>,
    /// Folders of the user's files it mounts, outside its own data folder.
    pub shared_folders: Vec<String>,
    /// Server folders outside the files root (`/etc`, `/`...), other apps'
    /// data and paths that climb out with `..`.
    pub system_paths: Vec<String>,
    /// Security options that turn the kernel's confinement off
    /// (`seccomp:unconfined`, `apparmor:unconfined`, `label:disable`...).
    pub security_options: Vec<String>,
}

/// Namespace keys that share the server's own namespace when set to `host`.
const HOST_NAMESPACES: [&str; 5] = ["pid", "ipc", "uts", "userns_mode", "cgroup"];

impl Permissions {
    /// Reads the permissions of an already rendered file. `own_data` is the
    /// app's data folder and `files_root` the user's files.
    pub fn of(file: &ComposeFile, own_data: &str, files_root: &str) -> Self {
        let mut p = Self::default();
        for (_, s) in file.services() {
            p.host_network |= text(s, "network_mode") == Some("host");
            p.privileged |= s.get("privileged").and_then(Value::as_bool) == Some(true);
            p.host_processes |= HOST_NAMESPACES.iter().any(|key| text(s, key) == Some("host"));
            p.devices.extend(devices(s));
            p.devices
                .extend(strings(s, "device_cgroup_rules").map(str::to_owned));
            p.capabilities.extend(strings(s, "cap_add").map(str::to_owned));
            p.security_options.extend(
                strings(s, "security_opt")
                    .filter(|o| unconfines(o))
                    .map(str::to_owned),
            );
            for host in bind_sources(s) {
                p.add_path(host, own_data, files_root);
            }
        }
        for list in [
            &mut p.devices,
            &mut p.capabilities,
            &mut p.shared_folders,
            &mut p.system_paths,
            &mut p.security_options,
        ] {
            list.sort();
            list.dedup();
        }
        p
    }

    fn add_path(&mut self, host: &str, own_data: &str, files_root: &str) {
        let apps_data = format!("{}/AppData", files_root.trim_end_matches('/'));
        if host.contains("docker.sock") {
            self.docker_socket = true;
        } else if host.split('/').any(|part| part == "..") {
            // Checked as text, so a path that climbs could land anywhere.
            self.system_paths.push(host.to_owned());
        } else if inside(host, own_data) || host == "/etc/localtime" || host == "/etc/timezone" {
            // Its own folder and the clock are what every app gets.
        } else if inside(&apps_data, host) || inside(host, &apps_data) {
            // Every app's data folder, or another app's: their secrets too.
            self.system_paths.push(host.to_owned());
        } else if inside(host, files_root) {
            self.shared_folders.push(host.to_owned());
        } else {
            self.system_paths.push(host.to_owned());
        }
    }

    /// Whether these permissions ask for nothing that `granted` did not have,
    /// so an update with them needs no new consent.
    pub fn within(&self, granted: &Self) -> bool {
        let subset = |mine: &[String], theirs: &[String]| mine.iter().all(|m| theirs.contains(m));
        (!self.host_network || granted.host_network)
            && (!self.privileged || granted.privileged)
            && (!self.host_processes || granted.host_processes)
            && (!self.docker_socket || granted.docker_socket)
            && subset(&self.devices, &granted.devices)
            && subset(&self.capabilities, &granted.capabilities)
            && subset(&self.shared_folders, &granted.shared_folders)
            && subset(&self.system_paths, &granted.system_paths)
            && subset(&self.security_options, &granted.security_options)
    }

    /// Whether the app asks for anything beyond its own folder and ports.
    pub fn is_elevated(&self) -> bool {
        self.host_network
            || self.privileged
            || self.host_processes
            || self.docker_socket
            || !self.devices.is_empty()
            || !self.capabilities.is_empty()
            || !self.system_paths.is_empty()
            || !self.security_options.is_empty()
    }
}

fn text<'a>(s: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    s.get(key).and_then(Value::as_str)
}

fn strings<'a>(s: &'a Map<String, Value>, key: &str) -> impl Iterator<Item = &'a str> {
    s.get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

/// Host side of each `devices` entry, in short (`/dev/dri:/dev/dri`) or long
/// (`{source: /dev/dri}`) form.
fn devices(s: &Map<String, Value>) -> impl Iterator<Item = String> {
    s.get("devices")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|d| match d {
            Value::String(short) => short.split(':').next(),
            Value::Object(long) => long.get("source").and_then(Value::as_str),
            _ => None,
        })
        .map(str::to_owned)
}

/// Whether a `security_opt` entry switches a kernel guard off.
fn unconfines(option: &str) -> bool {
    let option = option.to_ascii_lowercase().replace('=', ":");
    option.ends_with(":unconfined") || option == "label:disable" || option == "systempaths:unconfined"
}

/// Host paths of bind mounts; named volumes (no leading `/` or `.`) are skipped.
fn bind_sources(s: &Map<String, Value>) -> impl Iterator<Item = &str> {
    s.get("volumes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| match v {
            Value::String(short) => short.split(':').next(),
            Value::Object(long) => long.get("source").and_then(Value::as_str),
            _ => None,
        })
        .filter(|host| host.starts_with('/') || host.starts_with('.'))
}

/// `path` is `root` or below it (by whole path segments).
fn inside(path: &str, root: &str) -> bool {
    let root = root.trim_end_matches('/');
    path == root || path.strip_prefix(root).is_some_and(|rest| rest.starts_with('/'))
}

#[cfg(test)]
#[path = "permissions_tests.rs"]
mod tests;
