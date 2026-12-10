use async_trait::async_trait;

use super::Timezone;
use crate::DomainError;

/// Port: the machine's own clock zone.
#[async_trait]
pub trait SystemTimezone: Send + Sync {
    /// Whether the machine knows this zone.
    async fn exists(&self, zone: &Timezone) -> Result<bool, DomainError>;
    /// Makes `zone` the machine's time zone. `Unavailable` where that cannot be done.
    async fn apply(&self, zone: &Timezone) -> Result<(), DomainError>;
    /// The zone the machine runs on now, or `None` when it cannot be told.
    async fn current(&self) -> Result<Option<Timezone>, DomainError>;
}
