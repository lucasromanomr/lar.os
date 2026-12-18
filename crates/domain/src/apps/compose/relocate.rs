//! Resolve the app's managed binds at launch. Store recipes and consent keep
//! their original paths, so an update cannot quietly put the app back there.

use std::path::Path;

use serde_json::{Value, json};

use super::{ComposeFile, settings::bind_source};
use crate::DomainError;

fn unsupported() -> DomainError {
    DomainError::conflict("app_data_unsupported", "the app needs a supported managed folder")
}

impl ComposeFile {
    /// Rewrite only the app's own data. No host folder may be created by
    /// Docker if the external disk has not been mounted at boot.
    pub fn relocate_data(&mut self, root: &str, destination: &str) -> Result<(), DomainError> {
        let mut changed = false;
        for (_, service) in self.services_mut() {
            let volumes = service.get_mut("volumes").and_then(Value::as_array_mut);
            for volume in volumes.into_iter().flatten() {
                let Some(source) = bind_source(volume) else {
                    continue;
                };
                if source.split('/').any(|p| p == "..") {
                    return Err(unsupported());
                }
                let Ok(suffix) = Path::new(source).strip_prefix(root) else {
                    continue;
                };
                let path = Path::new(destination).join(suffix);
                let source = path.to_str().ok_or_else(unsupported)?.trim_end_matches('/');
                if let Some(short) = volume.as_str() {
                    let mut parts = short.split(':').skip(1);
                    let target = parts
                        .next()
                        .filter(|s| s.starts_with('/'))
                        .ok_or_else(unsupported)?;
                    let read_only = match parts.next() {
                        Some("ro") => true,
                        None | Some("rw") => false,
                        _ => return Err(unsupported()),
                    };
                    if parts.next().is_some() {
                        return Err(unsupported());
                    }
                    *volume = json!({"type":"bind", "target":target, "read_only":read_only});
                }
                if !volume["bind"].is_null() && !volume["bind"].is_object() {
                    return Err(unsupported());
                }
                volume["bind"]["create_host_path"] = json!(false);
                volume["source"] = json!(source);
                changed = true;
            }
        }
        if !changed {
            return Err(unsupported());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moves_only_owned_mounts_and_never_creates_an_empty_replacement() {
        let mut file = ComposeFile::parse(
            "services:
  a:
    volumes:
      - /AppData/a:/all:ro
      - /AppData/ab:/sibling
      - {type: bind, source: /AppData/a/db, target: /db, bind: { propagation: rprivate }}
      - /Media:/media
      - cache:/cache",
        )
        .unwrap();
        file.relocate_data("/AppData/a", "/Volumes/Disk/data").unwrap();
        let v = &file.0["services"]["a"]["volumes"];
        assert_eq!(v[0]["source"], "/Volumes/Disk/data");
        assert_eq!(v[0]["read_only"], true);
        assert_eq!(v[0]["bind"]["create_host_path"], false);
        assert_eq!(v[1], "/AppData/ab:/sibling");
        assert_eq!(v[2]["source"], "/Volumes/Disk/data/db");
        assert_eq!(v[2]["bind"]["propagation"], "rprivate");
        assert_eq!(v[2]["bind"]["create_host_path"], false);
        assert_eq!(v[3], "/Media:/media");
        assert_eq!(v[4], "cache:/cache");
        assert!(file.relocate_data("/AppData/a", "/unused").is_err());
    }

    #[test]
    fn refuses_ambiguous_binds() {
        for bind in ["/a/../b:/db", "/a:/db:Z", "/b:/media", "/a"] {
            let mut file = ComposeFile::parse(&format!("services:\n  a:\n    volumes: ['{bind}']")).unwrap();
            assert!(file.relocate_data("/a", "/b").is_err());
        }
    }
}
