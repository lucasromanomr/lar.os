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
    /// Sees the server's processes (`pid: host`) or shared memory (`ipc: host`).
    pub host_processes: bool,
    /// Can control Docker itself, and with it the whole server.
    pub docker_socket: bool,
    /// Hardware it reaches (`/dev/dri`, `/dev/ttyUSB0`...).
    pub devices: Vec<String>,
    /// Extra kernel capabilities (`NET_ADMIN`...).
    pub capabilities: Vec<String>,
    /// Folders of the user's files it mounts, outside its own data folder.
    pub shared_folders: Vec<String>,
    /// Server folders outside the files root (`/etc`, `/`...).
    pub system_paths: Vec<String>,
}

impl Permissions {
    /// Reads the permissions of an already rendered file. `own_data` is the
    /// app's data folder and `files_root` the user's files.
    pub fn of(file: &ComposeFile, own_data: &str, files_root: &str) -> Self {
        let mut p = Self::default();
        for (_, s) in file.services() {
            p.host_network |= text(s, "network_mode") == Some("host");
            p.privileged |= s.get("privileged").and_then(Value::as_bool) == Some(true);
            p.host_processes |= text(s, "pid") == Some("host") || text(s, "ipc") == Some("host");
            p.devices
                .extend(strings(s, "devices").map(|d| d.split(':').next().unwrap_or(d).to_owned()));
            p.capabilities.extend(strings(s, "cap_add").map(str::to_owned));
            for host in bind_sources(s) {
                p.add_path(host, own_data, files_root);
            }
        }
        for list in [
            &mut p.devices,
            &mut p.capabilities,
            &mut p.shared_folders,
            &mut p.system_paths,
        ] {
            list.sort();
            list.dedup();
        }
        p
    }

    fn add_path(&mut self, host: &str, own_data: &str, files_root: &str) {
        if host.ends_with("docker.sock") {
            self.docker_socket = true;
        } else if inside(host, own_data) || host == "/etc/localtime" || host == "/etc/timezone" {
            // Its own folder and the clock are what every app gets.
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
mod tests {
    use super::*;

    #[test]
    fn plain_apps_ask_for_nothing() {
        let f = ComposeFile::parse(
            "services:\n  a:\n    image: x\n    volumes: ['/srv/AppData/a:/c', '/etc/localtime:/etc/localtime:ro', 'named:/n']\n",
        )
        .unwrap();
        let p = Permissions::of(&f, "/srv/AppData/a", "/srv");
        assert_eq!(p, Permissions::default());
        assert!(!p.is_elevated());
    }

    #[test]
    fn lists_every_power() {
        let f = ComposeFile::parse(
            "services:
  a:
    image: x
    network_mode: host
    privileged: true
    pid: host
    devices: ['/dev/dri:/dev/dri', '/dev/dri']
    cap_add: [NET_ADMIN]
    volumes:
      - /var/run/docker.sock:/var/run/docker.sock
      - /srv/Media:/media
      - {type: bind, source: /etc, target: /host-etc}
      - /srvx:/x
",
        )
        .unwrap();
        let p = Permissions::of(&f, "/srv/AppData/a", "/srv/");
        assert!(p.host_network && p.privileged && p.host_processes && p.docker_socket);
        assert_eq!(p.devices, ["/dev/dri"]);
        assert_eq!(p.capabilities, ["NET_ADMIN"]);
        assert_eq!(p.shared_folders, ["/srv/Media"]);
        assert_eq!(p.system_paths, ["/etc", "/srvx"]);
        assert!(p.is_elevated());
        assert!(Permissions::default().within(&p));
        assert!(p.within(&p));
        assert!(!p.within(&Permissions::default()));
        let more = Permissions {
            capabilities: vec!["SYS_ADMIN".into()],
            ..p.clone()
        };
        assert!(!more.within(&p));
    }
}
