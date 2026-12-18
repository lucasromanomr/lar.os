//! An optional existing folder granted to the main service of a Store app.

use serde_json::Value;

use super::{ComposeFile, VolumeOverride};
use crate::DomainError;
use crate::files::{HOMES_FOLDER, RelativePath};

/// The app-facing path of an extra library. Recipes retain their original mounts.
pub const LIBRARY_TARGET: &str = "/laros-library";

/// What the administrator explicitly selected in the install dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppLibrary {
    pub service: String,
    pub folder: RelativePath,
    pub writable: bool,
}

impl AppLibrary {
    /// Never grant the whole server, app secrets or another user's home.
    pub fn check_folder(folder: &RelativePath) -> Result<(), DomainError> {
        let mut segments = folder.as_str().split('/');
        let top = segments.next().unwrap_or_default();
        // A disk root can contain a private app folder now or after a later
        // move. Offer only individual libraries alongside those folders.
        let reserved = top == "Volumes"
            && segments.nth(1).is_none_or(|name| {
                name.starts_with("LarOS-")
                    && name.rsplit_once('-').is_some_and(|(_, nonce)| {
                        nonce.len() == 16 && nonce.bytes().all(|b| b.is_ascii_hexdigit())
                    })
            });
        if reserved
            || matches!(top, "" | "AppData" | HOMES_FOLDER)
            || folder.as_str().chars().any(char::is_control)
        {
            return Err(library_error());
        }
        Ok(())
    }

    /// Bind only to the service shown in the plan, at a fresh target.
    pub fn volume(&self, file: &ComposeFile, main: &str, root: &str) -> Result<VolumeOverride, DomainError> {
        Self::check_folder(&self.folder)?;
        if self.service != main || !file.accepts_library(main) {
            return Err(DomainError::conflict(
                "app_library_changed",
                "the service can no longer mount this library",
            ));
        }
        Ok(VolumeOverride {
            service: main.to_owned(),
            host_path: format!("{}/{}", root.trim_end_matches('/'), self.folder.as_str()),
            container_path: LIBRARY_TARGET.to_owned(),
            read_only: !self.writable,
        })
    }
}

/// A library must be an existing folder in Files, without symbolic links.
pub fn library_error() -> DomainError {
    DomainError::invalid("app_library_unavailable", "choose an available library in Files")
}

impl ComposeFile {
    /// Do not obscure a volume from the recipe or guess which service should see personal files.
    pub fn accepts_library(&self, main: &str) -> bool {
        let Some((_, service)) = self.services().find(|(name, _)| *name == main) else {
            return false;
        };
        let Some(volumes) = service.get("volumes") else {
            return true;
        };
        volumes.as_array().is_some_and(|volumes| {
            volumes.iter().all(|v| {
                let target = match v {
                    Value::String(short) => short.split(':').nth(1).unwrap_or(short),
                    _ => v.get("target").and_then(Value::as_str).unwrap_or_default(),
                };
                let target = std::path::Path::new(target);
                target.is_absolute()
                    && !target.starts_with(LIBRARY_TARGET)
                    && !std::path::Path::new(LIBRARY_TARGET).starts_with(target)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protects_private_roots_and_preserves_other_mounts() {
        assert!(AppLibrary::check_folder(&RelativePath::parse("Volumes/Disk/Music").unwrap()).is_ok());
        for path in [
            "",
            "Volumes",
            "Volumes/Disk",
            "Volumes/Disk/LarOS-photos-0123456789abcdef/data",
            "AppData",
            "AppData/other",
            "Users/family",
            "Media/bad\nname",
        ] {
            assert!(AppLibrary::check_folder(&RelativePath::parse(path).unwrap()).is_err());
        }
        for volume in [
            "'vol:/laros-library:ro'",
            "'/laros-library/sub'",
            "{type: bind, target: /laros-library/}",
        ] {
            let file = ComposeFile::parse(&format!("services:\n  web:\n    volumes: [{volume}]")).unwrap();
            assert!(!file.accepts_library("web"));
        }
        let file =
            ComposeFile::parse("services:\n  web:\n    image: demo\n    volumes: ['vol:/data']").unwrap();
        assert!(file.accepts_library("web"));
        let mut choice = AppLibrary {
            service: "web".into(),
            folder: RelativePath::parse("Media/Music").unwrap(),
            writable: false,
        };
        let v = choice.volume(&file, "web", "/DATA/").unwrap();
        assert!(v.read_only);
        assert_eq!(v.host_path, "/DATA/Media/Music");
        assert!(choice.volume(&file, "changed", "/DATA").is_err());
        choice.writable = true;
        assert!(!choice.volume(&file, "web", "/DATA").unwrap().read_only);
    }
}
