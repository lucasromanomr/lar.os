use async_trait::async_trait;

use super::{ProcessInfo, SystemMetrics, SystemSummary};
use crate::DomainError;

/// Port: reads the current state of the host machine.
#[async_trait]
pub trait SystemProbe: Send + Sync {
    async fn summary(&self) -> Result<SystemSummary, DomainError>;
}

/// Port: samples live usage. Rates compare against the previous sample the
/// adapter kept, so the first call may report zeros.
#[async_trait]
pub trait MetricsProbe: Send + Sync {
    async fn metrics(&self) -> Result<SystemMetrics, DomainError>;
}

/// Port: lists running processes, unsorted. CPU shares compare against the
/// previous listing, so the first call may report zeros.
#[async_trait]
pub trait ProcessProbe: Send + Sync {
    async fn processes(&self) -> Result<Vec<ProcessInfo>, DomainError>;
}
