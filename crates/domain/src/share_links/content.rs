use async_trait::async_trait;

use crate::DomainError;
use crate::files::{ByteRange, Download, Entry, RelativePath};

/// Port: read-only access to what a link shares.
///
/// `inner` paths are resolved against the shared folder itself, so a symlink
/// inside it can never reach the rest of the files root (`Forbidden`).
#[async_trait]
pub trait ShareContent: Send + Sync {
    /// The item at `path` (relative to the files root), symlinks followed
    /// inside the root.
    async fn stat(&self, path: &RelativePath) -> Result<Entry, DomainError>;
    /// Items of `inner` inside the shared folder `folder`; entry paths are
    /// relative to `folder`.
    async fn list(&self, folder: &RelativePath, inner: &RelativePath) -> Result<Vec<Entry>, DomainError>;
    /// Streams `shared` itself when `inner` is the root, else the file `inner`
    /// inside the shared folder `shared`.
    async fn download(
        &self,
        shared: &RelativePath,
        inner: &RelativePath,
        range: Option<ByteRange>,
    ) -> Result<Download, DomainError>;
}
