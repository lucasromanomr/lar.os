//! Turning a store or user compose file into the one the LarOS runs.

use std::collections::BTreeMap;

use serde_json::Value;

use super::ComposeFile;
use super::substitute::substitute;
use crate::DomainError;

/// Where store files keep everything on the host (Compose layout).
const STORE_DATA_ROOT: &str = "/DATA";

/// How to adapt a compose file to this server.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RenderSettings {
    /// Variables to fill in where the file says `$Name` or `${Name}`.
    pub vars: Vec<(String, String)>,
    /// Host folder that replaces `/DATA` in bind mounts (the files root).
    /// `None` leaves paths as they are.
    pub data_root: Option<String>,
    /// Published host ports to move: port in the file → port to publish.
    pub port_moves: BTreeMap<u16, u16>,
    /// Environment variables a service declares without a value that get
    /// this value instead (an empty `TZ:` in a store file gets the server's zone).
    pub fill_empty: Vec<(String, String)>,
}

impl ComposeFile {
    /// Parses `text` after filling in the variables, then moves `/DATA` bind
    /// mounts and published ports as `settings` says. Named volumes and every
    /// other key are left exactly as written.
    pub fn render(text: &str, settings: &RenderSettings) -> Result<Self, DomainError> {
        let mut file = Self::parse(&substitute(text, &settings.vars))?;
        for (_, service) in file.services_mut() {
            if let Some(root) = &settings.data_root
                && let Some(volumes) = service.get_mut("volumes").and_then(Value::as_array_mut)
            {
                volumes.iter_mut().for_each(|v| move_volume(v, root));
            }
            super::ports::move_published(service, &settings.port_moves);
            super::fill_empty::fill_empty_env(service, &settings.fill_empty);
        }
        Ok(file)
    }
}

fn move_volume(volume: &mut Value, root: &str) {
    match volume {
        Value::String(short) => {
            let (host, rest) = short.split_once(':').unwrap_or((short.as_str(), ""));
            if let Some(moved) = move_data_path(host, root) {
                *short = if rest.is_empty() {
                    moved
                } else {
                    format!("{moved}:{rest}")
                };
            }
        }
        Value::Object(long) => {
            if let Some(Value::String(source)) = long.get_mut("source")
                && let Some(moved) = move_data_path(source, root)
            {
                *source = moved;
            }
        }
        _ => {}
    }
}

/// `/DATA/AppData/x` → `<root>/AppData/x`; other paths are left alone.
fn move_data_path(host: &str, root: &str) -> Option<String> {
    let rest = host.strip_prefix(STORE_DATA_ROOT)?;
    (rest.is_empty() || rest.starts_with('/')).then(|| format!("{}{rest}", root.trim_end_matches('/')))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const STORE_FILE: &str = "services:
  sync:
    image: syncthing:1
    environment: { PUID: $PUID, TZ: $TZ }
    ports: ['8384:8384', {target: 22000, published: '22000'}]
    volumes:
      - /DATA/AppData/$AppID/config:/config
      - {type: bind, source: /DATA, target: /DATA}
      - {type: bind, source: /DATAX, target: /x}
      - cache:/cache
volumes:
  cache: {external: true, name: old_cache}
";

    #[test]
    fn renders_variables_paths_and_ports() {
        let settings = RenderSettings {
            vars: vec![
                ("AppID".into(), "sync".into()),
                ("PUID".into(), "1000".into()),
                ("TZ".into(), "UTC".into()),
            ],
            data_root: Some("/srv/files/".into()),
            port_moves: BTreeMap::from([(8384, 18384)]),
            fill_empty: vec![],
        };
        let f = ComposeFile::render(STORE_FILE, &settings).unwrap();
        let s = &f.0["services"]["sync"];
        assert_eq!(s["environment"], json!({ "PUID": 1000, "TZ": "UTC" }));
        assert_eq!(
            s["ports"],
            json!(["18384:8384", { "target": 22000, "published": "22000" }])
        );
        assert_eq!(s["volumes"][0], json!("/srv/files/AppData/sync/config:/config"));
        assert_eq!(s["volumes"][1]["source"], json!("/srv/files"));
        assert_eq!(s["volumes"][2]["source"], json!("/DATAX"));
        assert_eq!(s["volumes"][3], json!("cache:/cache"));
        assert_eq!(
            f.0["volumes"]["cache"],
            json!({ "external": true, "name": "old_cache" })
        );
    }

    #[test]
    fn no_data_root_keeps_paths() {
        let f = ComposeFile::render(STORE_FILE, &RenderSettings::default()).unwrap();
        assert_eq!(
            f.0["services"]["sync"]["volumes"][0],
            json!("/DATA/AppData/$AppID/config:/config")
        );
    }
}
