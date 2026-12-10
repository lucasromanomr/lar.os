use async_trait::async_trait;

use super::SystemSummary;
use crate::DomainError;

/// Port: reads the current state of the host machine.
#[async_trait]
pub trait SystemProbe: Send + Sync {
    async fn summary(&self) -> Result<SystemSummary, DomainError>;
}
