//! What a cleanup did.

use super::CleanupItem;

/// An item Docker refused to remove, with its English reason for logs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedItem {
    pub item: CleanupItem,
    pub reason: String,
}

/// The result of a cleanup.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CleanupReport {
    pub removed: Vec<CleanupItem>,
    pub failed: Vec<FailedItem>,
    /// Bytes given back: the sizes of what was removed, and what Docker
    /// reported for the build cache.
    pub freed: u64,
}
