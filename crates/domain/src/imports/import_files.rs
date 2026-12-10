use async_trait::async_trait;

use super::{CancelSignal, CopyOp, ImportMode, SourceFile};
use crate::DomainError;
use crate::files::RelativePath;

/// How one transfer ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transfer {
    /// The target exists complete (and the source is gone for a move).
    Done,
    /// Stopped by the cancel signal; nothing was left at the target.
    Cancelled,
}

/// Port: the disk side of an import, always inside the files root.
///
/// Symlinks are never followed under the source, and a target is written to a
/// hidden temporary name next to it and renamed when complete, so no half file
/// is ever visible.
#[async_trait]
pub trait ImportFiles: Send + Sync {
    /// Both folders exist, and the real destination is not inside the real source.
    async fn check(&self, source: &RelativePath, destination: &RelativePath) -> Result<(), DomainError>;
    /// Every regular file below `source`; the EXIF month is read when `dates`.
    async fn scan(
        &self,
        source: &RelativePath,
        dates: bool,
        cancel: &CancelSignal,
    ) -> Result<Vec<SourceFile>, DomainError>;
    /// Size of what sits at `path`, `None` when nothing does.
    async fn size_of(&self, path: &RelativePath) -> Result<Option<u64>, DomainError>;
    /// Same size and same first and last 64 KiB: a cheap duplicate test.
    async fn same_content(&self, a: &RelativePath, b: &RelativePath) -> Result<bool, DomainError>;
    /// Copies `op.source` to `op.target` (which must not exist), keeping the
    /// modification time; deletes the source afterwards for a move. Calls
    /// `progress` with each chunk's size.
    async fn transfer(
        &self,
        op: &CopyOp,
        mode: ImportMode,
        cancel: &CancelSignal,
        progress: &(dyn Fn(u64) + Send + Sync),
    ) -> Result<Transfer, DomainError>;
}
