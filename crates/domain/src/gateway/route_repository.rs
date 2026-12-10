use async_trait::async_trait;

use super::{Hostname, NewRoute, Route, RouteChange, RouteId};
use crate::DomainError;

/// Stored gateway routes. Lookups by host run on every request, so adapters keep
/// them cheap (an in-memory copy refreshed on writes).
#[async_trait]
pub trait RouteRepository: Send + Sync {
    async fn list(&self) -> Result<Vec<Route>, DomainError>;
    /// The enabled route for `hostname`, if any.
    async fn find_enabled(&self, hostname: &Hostname) -> Result<Option<Route>, DomainError>;
    /// `Conflict` when another route already uses the host name.
    async fn insert(&self, route: NewRoute) -> Result<Route, DomainError>;
    /// `NotFound` when `id` does not exist.
    async fn update(&self, id: RouteId, change: RouteChange) -> Result<Route, DomainError>;
    /// `NotFound` when `id` does not exist.
    async fn delete(&self, id: RouteId) -> Result<(), DomainError>;
}
