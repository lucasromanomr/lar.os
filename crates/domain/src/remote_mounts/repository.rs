use std::path::Path;

use async_trait::async_trait;

use super::{RemoteMount, RemoteMountId, RemoteMountSpec};
use crate::DomainError;

/// Port: saved remote mounts, passwords included (server side only).
#[async_trait]
pub trait RemoteMountRepository: Send + Sync {
    /// Every saved mount, by name.
    async fn list(&self) -> Result<Vec<RemoteMount>, DomainError>;
    /// One mount; `NotFound` when the id is unknown.
    async fn get(&self, id: RemoteMountId) -> Result<RemoteMount, DomainError>;
    /// Saves a new mount. `Conflict` when another one already has the name.
    async fn insert(&self, spec: &RemoteMountSpec) -> Result<RemoteMount, DomainError>;
    /// Replaces the settings of a mount. `Conflict` on a name clash.
    async fn update(&self, id: RemoteMountId, spec: &RemoteMountSpec) -> Result<RemoteMount, DomainError>;
    /// Records where the mount went (`None` after unmounting).
    async fn set_mount_point(&self, id: RemoteMountId, at: Option<&Path>) -> Result<(), DomainError>;
    /// Removes a mount; `NotFound` when the id is unknown.
    async fn delete(&self, id: RemoteMountId) -> Result<(), DomainError>;
}
