use async_trait::async_trait;

use super::{Snapshot, SourceKind};
use crate::DomainError;

/// Port: another home server installed on this machine, read without changing it.
#[async_trait]
pub trait MigrationSource: Send + Sync {
    fn kind(&self) -> SourceKind;
    /// Everything LarOS can learn about the old system. `Unavailable` when it is not installed here.
    async fn read(&self) -> Result<Snapshot, DomainError>;
}
