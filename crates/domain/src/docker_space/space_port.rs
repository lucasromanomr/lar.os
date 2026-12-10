use async_trait::async_trait;

use super::{DockerImage, DockerInventory};
use crate::DomainError;

/// Port: Docker's disk usage, and the removals a cleanup makes.
///
/// Every removal is the gentle kind (no force): Docker itself refuses an
/// image or volume that something started using since the plan was made.
#[async_trait]
pub trait DockerSpace: Send + Sync {
    /// Images, containers, volumes and build cache as they are now.
    async fn inventory(&self) -> Result<DockerInventory, DomainError>;
    /// Removes a stopped container, keeping its volumes.
    async fn remove_container(&self, id: &str) -> Result<(), DomainError>;
    /// Removes an image: tag by tag when it has several, else by id.
    async fn remove_image(&self, image: &DockerImage) -> Result<(), DomainError>;
    async fn remove_volume(&self, name: &str) -> Result<(), DomainError>;
    /// Removes every build cache record no build uses; answers the bytes freed.
    async fn prune_build_cache(&self) -> Result<u64, DomainError>;
}
