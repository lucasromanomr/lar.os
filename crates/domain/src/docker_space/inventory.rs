//! What Docker holds on disk, as the cleanup rules see it.

use std::collections::BTreeMap;

/// Compose's label naming the project a container or volume belongs to.
pub const PROJECT_LABEL: &str = "com.docker.compose.project";

/// One local image.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DockerImage {
    /// `sha256:…`.
    pub id: String,
    /// `repository:tag` names, empty for a dangling image.
    pub tags: Vec<String>,
    /// `repository@sha256:…` names from the registry it came from.
    pub digests: Vec<String>,
    /// Bytes of every layer, shared ones included.
    pub size: u64,
    /// Bytes shared with other images, when Docker computed it.
    pub shared_size: Option<u64>,
}

impl DockerImage {
    /// Bytes only this image holds: what removing it alone frees.
    pub fn unique_size(&self) -> u64 {
        self.size.saturating_sub(self.shared_size.unwrap_or(0))
    }

    /// The name people know it by: its first tag, or its short id.
    pub fn label(&self) -> String {
        self.tags.first().cloned().unwrap_or_else(|| short_id(&self.id))
    }
}

/// Whether a container is running, or stopped for good.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerRun {
    /// Running, paused, restarting or being removed: never cleaned.
    Active,
    /// Exited, created but never started, or dead.
    Stopped,
}

/// One container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockerContainer {
    pub id: String,
    /// Name without Docker's leading `/`.
    pub name: String,
    /// Id of the image it was created from (`sha256:…`).
    pub image_id: String,
    pub run: ContainerRun,
    /// Bytes its writable layer holds.
    pub size: u64,
    pub labels: BTreeMap<String, String>,
    /// Names of the volumes it mounts.
    pub volumes: Vec<String>,
}

impl DockerContainer {
    /// Its Compose project, when it has one.
    pub fn project(&self) -> Option<&str> {
        self.labels.get(PROJECT_LABEL).map(String::as_str)
    }
}

/// One volume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockerVolume {
    pub name: String,
    pub labels: BTreeMap<String, String>,
    /// Bytes, when Docker measured it.
    pub size: Option<u64>,
}

impl DockerVolume {
    /// Its Compose project, when it has one.
    pub fn project(&self) -> Option<&str> {
        self.labels.get(PROJECT_LABEL).map(String::as_str)
    }

    /// Made by `docker run -v /path` or a Compose service without a name:
    /// Docker's anonymous label, or a bare 64-character hex name.
    pub fn is_anonymous(&self) -> bool {
        self.labels.contains_key("com.docker.volume.anonymous")
            || (self.name.len() == 64 && self.name.bytes().all(|b| b.is_ascii_hexdigit()))
    }
}

/// The build cache as a whole.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BuildCache {
    /// Records in the cache.
    pub count: u64,
    pub size: u64,
    /// Bytes of records no build uses now.
    pub reclaimable: u64,
}

/// Everything Docker holds, read in one go.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DockerInventory {
    pub images: Vec<DockerImage>,
    pub containers: Vec<DockerContainer>,
    pub volumes: Vec<DockerVolume>,
    pub build_cache: BuildCache,
}

/// `sha256:0123456789ab…` → `0123456789ab`, the 12 characters Docker shows.
pub fn short_id(id: &str) -> String {
    let hex = id.split_once(':').map_or(id, |(_, hex)| hex);
    hex.get(..12).unwrap_or(hex).to_owned()
}
