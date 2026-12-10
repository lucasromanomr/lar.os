use async_trait::async_trait;

use super::HourEnergy;
use crate::DomainError;

/// Port: hourly energy totals.
#[async_trait]
pub trait EnergyStore: Send + Sync {
    /// Adds each hour's Wh to what is already stored for that hour, in one transaction.
    async fn add_hours(&self, hours: &[HourEnergy]) -> Result<(), DomainError>;
    /// Hours whose start is in `[from, to)` (Unix seconds), oldest first.
    async fn hours_between(&self, from: i64, to: i64) -> Result<Vec<HourEnergy>, DomainError>;
    /// Deletes hours that start before `before` (Unix seconds). Returns how many went.
    async fn prune_before(&self, before: i64) -> Result<u64, DomainError>;
}
