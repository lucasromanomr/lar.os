use async_trait::async_trait;

use super::RelativePath;
use crate::DomainError;

/// What an item holds: for a file, itself; for a folder, everything below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TreeInfo {
    /// Files and links (links count as themselves, never followed).
    pub files: u64,
    /// Folders below the item, not counting the item itself.
    pub folders: u64,
    pub bytes: u64,
    /// The walk stopped at its limit; the numbers are a lower bound.
    pub truncated: bool,
}

/// Port: measures a file or folder tree.
#[async_trait]
pub trait TreeMeasurer: Send + Sync {
    async fn measure(&self, path: &RelativePath) -> Result<TreeInfo, DomainError>;
}
