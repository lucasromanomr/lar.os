use std::path::PathBuf;

use async_trait::async_trait;

use super::ShareKind;
use crate::DomainError;

/// Port: the live mount table of the machine.
#[async_trait]
pub trait MountTable: Send + Sync {
    /// Mount points of every mounted filesystem of `kind` (`cifs`/`smb3`, `nfs`/`nfs4`).
    async fn mounted(&self, kind: ShareKind) -> Result<Vec<PathBuf>, DomainError>;
}
