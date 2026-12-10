//! Port: where exposures are kept.

use async_trait::async_trait;

use super::{Exposure, ExposureMode, ExposurePort};
use crate::DomainError;
use crate::gateway::RouteId;

/// Stored exposures (`tailscale_exposures`).
#[async_trait]
pub trait ExposureStore: Send + Sync {
    async fn list(&self) -> Result<Vec<Exposure>, DomainError>;
    /// `Conflict` when the port is already taken.
    async fn insert(
        &self,
        route_id: RouteId,
        mode: ExposureMode,
        port: ExposurePort,
        internal_port: u16,
    ) -> Result<Exposure, DomainError>;
    /// Records a new loopback port after a restart could not get the old one.
    async fn set_internal_port(&self, id: i64, internal_port: u16) -> Result<(), DomainError>;
    /// `NotFound` when `id` does not exist.
    async fn delete(&self, id: i64) -> Result<(), DomainError>;
}
