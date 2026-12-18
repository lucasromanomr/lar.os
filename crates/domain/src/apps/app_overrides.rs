//! Container changes the user adds on top of an app's compose file:
//! image tags, host ports, variables, folders and labels. They are applied
//! when the file is rendered, so the file itself never changes.

use std::collections::BTreeSet;

use super::{ComposeFile, PortProtocol};
use crate::DomainError;

/// The user's additions to an app's services. The default adds nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppOverrides {
    pub image_tags: Vec<ImageTagOverride>,
    pub ports: Vec<PortOverride>,
    pub env: Vec<EnvOverride>,
    pub volumes: Vec<VolumeOverride>,
    pub labels: Vec<LabelOverride>,
}

/// A literal Docker tag for one service in the app's original repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageTagOverride {
    pub service: String,
    pub tag: String,
}

/// Publishes a container port of `service` on another host port (or adds it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortOverride {
    pub service: String,
    pub container_port: u16,
    pub protocol: PortProtocol,
    pub host_port: u16,
}

/// Sets an environment variable of `service`.
#[derive(Clone, PartialEq, Eq)]
pub struct EnvOverride {
    pub service: String,
    pub name: String,
    pub value: String,
}

/// Mounts a host folder into `service`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VolumeOverride {
    pub service: String,
    /// Absolute, inside the files root or the app's own data folder.
    pub host_path: String,
    /// Absolute path inside the container.
    pub container_path: String,
    pub read_only: bool,
}

/// Adds a label to `service`'s containers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelOverride {
    pub service: String,
    pub key: String,
    pub value: String,
}

/// Values may hold passwords: they never reach a log through `Debug`.
impl std::fmt::Debug for EnvOverride {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EnvOverride")
            .field("service", &self.service)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// Label prefixes Docker and the LarOS itself rely on.
const RESERVED_LABELS: [&str; 3] = ["com.docker.", "lar.", "io.lar."];
const MAX_VALUE: usize = 4096;
const MAX_PATH: usize = 4096;

impl AppOverrides {
    /// Most entries of each kind.
    pub const MAX_ENTRIES: usize = 128;

    /// Whether nothing is added.
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    /// Checks every entry against `file`'s services. Extra folders must be
    /// inside one of `roots` (the files root and the app's data folder).
    pub fn check(&self, file: &ComposeFile, roots: &[&str]) -> Result<(), DomainError> {
        let lens = [
            self.image_tags.len(),
            self.ports.len(),
            self.env.len(),
            self.volumes.len(),
            self.labels.len(),
        ];
        if lens.iter().any(|&n| n > Self::MAX_ENTRIES) {
            let max = Self::MAX_ENTRIES;
            let text = format!("at most {max} entries of each kind");
            return Err(DomainError::invalid("app_overrides_too_many", text).with("max", max));
        }
        let services: BTreeSet<&str> = file.services().map(|(name, _)| name).collect();
        let all = self
            .ports
            .iter()
            .map(|p| &p.service)
            .chain(self.env.iter().map(|e| &e.service));
        let all = all
            .chain(self.volumes.iter().map(|v| &v.service))
            .chain(self.labels.iter().map(|l| &l.service));
        for service in all {
            if !services.contains(service.as_str()) {
                let text = format!("the app has no service named {service}");
                return Err(DomainError::invalid("app_service_unknown", text).with("service", service));
            }
        }
        file.check_image_tags(&self.image_tags)?;
        self.check_ports()?;
        self.check_env()?;
        self.check_volumes(roots)?;
        self.check_labels()
    }

    fn check_ports(&self) -> Result<(), DomainError> {
        let mut hosts = BTreeSet::new();
        let mut targets = BTreeSet::new();
        for p in &self.ports {
            if p.host_port == 0 || p.container_port == 0 {
                return Err(DomainError::invalid(
                    "app_port_range",
                    "ports must be between 1 and 65535",
                ));
            }
            if !hosts.insert((p.host_port, p.protocol)) {
                let text = format!("host port {} is used twice", p.host_port);
                return Err(DomainError::invalid("app_host_port_twice", text).with("port", p.host_port));
            }
            if !targets.insert((&p.service, p.container_port, p.protocol)) {
                let text = format!("container port {} is listed twice", p.container_port);
                return Err(
                    DomainError::invalid("app_container_port_twice", text).with("port", p.container_port)
                );
            }
        }
        Ok(())
    }

    fn check_env(&self) -> Result<(), DomainError> {
        let mut seen = BTreeSet::new();
        for e in &self.env {
            if !is_env_name(&e.name) {
                let text = format!("{} is not a valid variable name", e.name);
                return Err(DomainError::invalid("app_env_name_invalid", text).with("name", &e.name));
            }
            check_value(&e.value)?;
            if !seen.insert((&e.service, &e.name)) {
                let text = format!("the variable {} is listed twice", e.name);
                return Err(DomainError::invalid("app_env_twice", text).with("name", &e.name));
            }
        }
        Ok(())
    }

    fn check_volumes(&self, roots: &[&str]) -> Result<(), DomainError> {
        let mut seen = BTreeSet::new();
        for v in &self.volumes {
            if !is_clean_absolute(&v.host_path) || !roots.iter().any(|r| is_inside(&v.host_path, r)) {
                let text = format!(
                    "{} must be a folder inside the files or the app's data folder",
                    v.host_path
                );
                return Err(DomainError::invalid("app_volume_outside_roots", text).with("path", &v.host_path));
            }
            if !is_clean_absolute(&v.container_path) || v.container_path == "/" {
                let text = format!("{} is not an absolute container path", v.container_path);
                return Err(
                    DomainError::invalid("app_container_path_invalid", text).with("path", &v.container_path)
                );
            }
            if !seen.insert((&v.service, &v.container_path)) {
                let text = format!("{} is mounted twice", v.container_path);
                return Err(DomainError::invalid("app_volume_twice", text).with("path", &v.container_path));
            }
        }
        Ok(())
    }

    fn check_labels(&self) -> Result<(), DomainError> {
        let mut seen = BTreeSet::new();
        for l in &self.labels {
            if !is_label_key(&l.key) {
                let text = format!("{} is not a valid label", l.key);
                return Err(DomainError::invalid("app_label_invalid", text).with("key", &l.key));
            }
            let lower = l.key.to_ascii_lowercase();
            if RESERVED_LABELS.iter().any(|p| lower.starts_with(p)) {
                let text = format!("labels starting with {} are reserved", l.key);
                return Err(DomainError::invalid("app_label_reserved", text).with("key", &l.key));
            }
            check_value(&l.value)?;
            if !seen.insert((&l.service, &l.key)) {
                let text = format!("the label {} is listed twice", l.key);
                return Err(DomainError::invalid("app_label_twice", text).with("key", &l.key));
            }
        }
        Ok(())
    }
}

/// `[A-Za-z_][A-Za-z0-9_]*`, at most 256 characters.
pub(super) fn is_env_name(name: &str) -> bool {
    let mut chars = name.chars();
    name.len() <= 256
        && chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Label syntax, including reserved names which are read-only in settings.
pub(super) fn is_label_key(key: &str) -> bool {
    let fine = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '/');
    !key.is_empty() && key.len() <= 256 && key.chars().all(fine)
}

fn check_value(value: &str) -> Result<(), DomainError> {
    if value.len() > MAX_VALUE || value.contains('\0') {
        let text = format!("values are limited to {MAX_VALUE} bytes");
        return Err(DomainError::invalid("app_value_too_long", text).with("max", MAX_VALUE));
    }
    Ok(())
}

/// Absolute, without `.`, `..`, empty parts or control characters.
fn is_clean_absolute(path: &str) -> bool {
    let Some(rest) = path.strip_prefix('/') else {
        return false;
    };
    path.len() <= MAX_PATH
        && !path.chars().any(char::is_control)
        && (rest.is_empty() || rest.split('/').all(|part| !matches!(part, "" | "." | "..")))
}

/// `path` is `root` or below it.
fn is_inside(path: &str, root: &str) -> bool {
    let root = root.trim_end_matches('/');
    !root.is_empty() && (path == root || path.strip_prefix(root).is_some_and(|r| r.starts_with('/')))
}

#[cfg(test)]
#[path = "app_overrides_tests.rs"]
mod tests;
