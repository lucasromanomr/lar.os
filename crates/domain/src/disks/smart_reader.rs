use async_trait::async_trait;

use super::{Disk, SmartData};
use crate::DomainError;

/// Port: reads SMART from a drive. `Unavailable` when the tool is missing.
#[async_trait]
pub trait SmartReader: Send + Sync {
    async fn read(&self, disk: &Disk) -> Result<SmartData, DomainError>;
}
