//! Ports the install, update and remove jobs need from the outside world.

use std::collections::BTreeSet;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;

use async_trait::async_trait;

use super::{
    AppEvent, AppId, ComposeProject, DataFolder, EventStream, ImageRef, LocalImage, OwnershipReport,
};
use crate::DomainError;

/// One line Compose printed while it worked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposeLine {
    pub text: String,
    /// Printed on standard error, where Compose writes its progress too, so
    /// this alone does not mean something went wrong.
    pub stderr: bool,
}

/// Port: `docker compose`, for what only Compose does well (networks,
/// volumes, dependency order, waiting for health).
#[async_trait]
pub trait ComposeRunner: Send + Sync {
    /// Creates or updates the project's containers from `file` without pulling,
    /// and waits until they run (and are healthy, where a check exists).
    /// Every line Compose prints goes to `output` as it comes.
    async fn up(
        &self,
        project: &ComposeProject,
        file: &Path,
        output: &(dyn Fn(ComposeLine) + Send + Sync),
    ) -> Result<(), DomainError>;
    /// Stops and removes the project's containers; with `volumes`, its named volumes too.
    async fn down(
        &self,
        project: &ComposeProject,
        file: Option<&Path>,
        volumes: bool,
    ) -> Result<(), DomainError>;
}

/// Port: an app's files on disk. Every path stays inside the apps folder or
/// the app's own data folder.
#[async_trait]
pub trait AppFiles: Send + Sync {
    /// Refuse a library unless the adapter can verify it on the local disk.
    async fn verify_library(&self, _folder: &crate::files::RelativePath) -> Result<(), DomainError> {
        Err(super::library_error())
    }

    /// Writes the compose file the app runs from and returns its path.
    async fn write_compose(&self, id: &AppId, yaml: &str) -> Result<PathBuf, DomainError>;
    /// The app's current compose file, if it has one.
    async fn read_compose(&self, id: &AppId) -> Result<Option<String>, DomainError>;
    /// Path of the current compose file, whether or not it exists.
    fn compose_path(&self, id: &AppId) -> PathBuf;
    /// Writes the app's original compose file, before its settings were applied.
    async fn write_base(&self, id: &AppId, yaml: &str) -> Result<(), DomainError>;
    /// The original compose file, if one was written (apps installed before
    /// settings existed only have the compose file they run from).
    async fn read_base(&self, id: &AppId) -> Result<Option<String>, DomainError>;
    /// Digest of the compose file the user accepted for the app (see
    /// [`super::ComposeDigest`]); `None` for apps installed before approvals.
    async fn read_approval(&self, id: &AppId) -> Result<Option<String>, DomainError>;
    /// Keeps `digest` as the accepted file's digest.
    async fn write_approval(&self, id: &AppId, digest: &str) -> Result<(), DomainError>;
    /// The file the app came with, kept aside while the user's own edit of
    /// it is the original file; `None` when the user never edited it.
    async fn read_original(&self, id: &AppId) -> Result<Option<String>, DomainError>;
    /// Keeps `yaml` as the file the app came with, or forgets it (`None`).
    async fn write_original(&self, id: &AppId, yaml: Option<&str>) -> Result<(), DomainError>;
    /// Saves the original file with its rollback metadata as the previous version.
    async fn write_previous(&self, id: &AppId, yaml: &str) -> Result<(), DomainError>;
    /// The previous version's compose file, if one was kept.
    async fn read_previous(&self, id: &AppId) -> Result<Option<String>, DomainError>;
    /// Verified physical location when this app was moved to another disk.
    async fn active_data(&self, _id: &AppId) -> Result<Option<String>, DomainError> {
        Ok(None)
    }
    /// Verify the requested disk, source and free space before interrupting the app.
    async fn check_data_move(&self, _id: &AppId, _uuid: &str) -> Result<(), DomainError> {
        Err(DomainError::Unavailable("app data move"))
    }
    /// Copy and verify a stopped app's managed tree, then persist its new location.
    async fn move_data(&self, _id: &AppId, _uuid: &str) -> Result<(), DomainError> {
        Err(DomainError::Unavailable("app data move"))
    }
    /// Forget the move without touching either copy.
    async fn restore_location(&self, _id: &AppId) -> Result<(), DomainError> {
        Err(DomainError::Unavailable("app data move"))
    }
    /// Creates the app's data folder; `true` when it already existed.
    async fn ensure_data_dir(&self, id: &AppId) -> Result<bool, DomainError>;
    /// The app's data folder, as a host path for compose files.
    fn data_dir(&self, id: &AppId) -> String;
    /// Whether a managed data directory can be swapped without following a symlink.
    async fn private_data_folder(&self, _id: &AppId, _path: &Path) -> bool {
        false
    }
    /// Deletes the app's compose files (not its data).
    async fn remove_app(&self, id: &AppId) -> Result<(), DomainError>;
    /// Deletes the app's data folder.
    async fn remove_data(&self, id: &AppId) -> Result<(), DomainError>;
    /// Creates each missing `folders` entry inside the app's data folder,
    /// owned by its owner. With `repair`, existing entries below each folder
    /// that belong to root are handed to its owner too. Links are never
    /// followed and files are never created; nothing outside the app's data
    /// folder is touched.
    async fn own_data_folders(
        &self,
        id: &AppId,
        folders: &[DataFolder],
        repair: bool,
    ) -> Result<OwnershipReport, DomainError>;
}

/// Port: Docker networks shared between apps.
#[async_trait]
pub trait AppNetworks: Send + Sync {
    /// Creates the bridge network `name` unless it exists.
    async fn ensure_network(&self, name: &str) -> Result<(), DomainError>;
}

/// Port: host ports already in use (listening sockets and container ports).
#[async_trait]
pub trait HostPorts: Send + Sync {
    async fn taken(&self) -> Result<BTreeSet<u16>, DomainError>;
}

/// Bytes of an image pull so far, summed over its layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PullProgress {
    pub done: u64,
    pub total: u64,
}

/// Independent observations made before an install. Missing data remains unknown.
#[derive(Debug, Default)]
pub struct ImageStorage {
    /// Free space on Docker's data filesystem.
    pub free_bytes: Option<u64>,
    /// Configuration digests of local images.
    pub local_configs: Option<BTreeSet<String>>,
    /// The index currently served for a reviewed tag.
    pub registry_digest: Option<String>,
}

/// Port: container images.
#[async_trait]
pub trait ImageStore: Send + Sync {
    /// Immutable registry digest for the image that created this container, independent of tags.
    async fn container_digest(
        &self,
        _container: &str,
        _repository: &str,
    ) -> Result<Option<String>, DomainError> {
        Ok(None)
    }
    /// Best-effort local storage and registry check for a reviewed image.
    async fn storage(&self, _reviewed: Option<&ImageRef>) -> ImageStorage {
        ImageStorage::default()
    }
    /// Downloads `image`, reporting progress as layers arrive.
    async fn pull(
        &self,
        image: &ImageRef,
        progress: &(dyn Fn(PullProgress) + Send + Sync),
    ) -> Result<(), DomainError>;
    /// Gives the local image `source` the extra name `target`.
    async fn tag(&self, source: &ImageRef, target: &ImageRef) -> Result<(), DomainError>;
    /// Whether `image` is on this machine.
    async fn exists(&self, image: &ImageRef) -> Result<bool, DomainError>;
    /// What Docker knows about the local image; `None` when it is not here.
    async fn local_image(&self, image: &ImageRef) -> Result<Option<LocalImage>, DomainError>;
    /// Digest the registry serves for `image` now (`sha256:…`).
    async fn remote_digest(&self, image: &ImageRef) -> Result<String, DomainError>;
    /// Platforms reported by the registry without pulling image layers, as
    /// `os/architecture`. An empty list means the metadata is inconclusive.
    async fn remote_platforms(&self, image: &ImageRef) -> Result<Vec<String>, DomainError>;
}

/// Port: the live event feed the UI listens to.
pub trait AppEvents: Send + Sync {
    /// Sends `event` to every listener; nobody listening is fine.
    fn publish(&self, event: AppEvent);
    /// Events from now on. A listener that falls behind skips what it missed.
    fn subscribe(&self) -> EventStream<AppEvent>;
}

/// A container change Docker reported for a Compose project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerEvent {
    pub project: String,
    /// Docker's action name: `start`, `die`, `health_status: healthy`...
    pub action: String,
}

/// Port: Docker's own event feed.
#[async_trait]
pub trait ContainerEvents: Send + Sync {
    /// Container events of Compose projects until the connection ends.
    async fn container_events(&self) -> Result<EventStream<ContainerEvent>, DomainError>;
}

/// A job's work, run in the background.
pub type BackgroundTask = Pin<Box<dyn Future<Output = ()> + Send + 'static>>;

/// Port: runs work after the request that asked for it has answered.
pub trait TaskRunner: Send + Sync {
    fn spawn(&self, task: BackgroundTask);
}
