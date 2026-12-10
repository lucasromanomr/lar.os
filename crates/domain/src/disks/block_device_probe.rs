use async_trait::async_trait;

use super::Disk;
use crate::DomainError;

/// Port: lists the physical disks and their partitions as the kernel sees them now.
#[async_trait]
pub trait BlockDeviceProbe: Send + Sync {
    async fn disks(&self) -> Result<Vec<Disk>, DomainError>;
}
