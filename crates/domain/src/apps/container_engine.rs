use std::collections::HashMap;
use std::pin::Pin;

use async_trait::async_trait;
use futures_core::Stream;

use super::{Container, ContainerAction, ContainerId, ContainerStats};
use crate::DomainError;

/// Log lines of a container as they are written. Ends when the container stops
/// or the reader drops it.
pub type LogStream = Pin<Box<dyn Stream<Item = Result<String, DomainError>> + Send>>;

/// Port: the container runtime (Docker). Every method answers
/// `DomainError::Unavailable` when the runtime is not installed or not running.
#[async_trait]
pub trait ContainerEngine: Send + Sync {
    /// Every container, running or not.
    async fn list(&self) -> Result<Vec<Container>, DomainError>;
    /// Usage of the given running containers, keyed by id. Containers that
    /// cannot be sampled are left out.
    async fn stats(&self, ids: &[ContainerId]) -> Result<HashMap<ContainerId, ContainerStats>, DomainError>;
    async fn act(&self, id: &ContainerId, action: ContainerAction) -> Result<(), DomainError>;
    /// The last `tail` lines of the container's output (stdout and stderr).
    async fn logs(&self, id: &ContainerId, tail: usize) -> Result<Vec<String>, DomainError>;
    /// The last `tail` lines, then every new line.
    async fn follow_logs(&self, id: &ContainerId, tail: usize) -> Result<LogStream, DomainError>;
}
