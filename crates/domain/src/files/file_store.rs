use async_trait::async_trait;

use super::{ByteRange, ByteStream, Download, Entry, FileName, RelativePath};
use crate::DomainError;

/// Port: the folder tree under the files root.
///
/// Implementations must keep every operation inside the root, refusing with
/// `Forbidden` any path whose real location (after symlinks) is outside it.
#[async_trait]
pub trait FileStore: Send + Sync {
    /// Items of a folder, in no particular order.
    async fn list(&self, dir: &RelativePath) -> Result<Vec<Entry>, DomainError>;
    async fn download(&self, path: &RelativePath, range: Option<ByteRange>) -> Result<Download, DomainError>;
    /// Writes `body` to `dir/name`, all or nothing.
    async fn upload(
        &self,
        dir: &RelativePath,
        name: &FileName,
        overwrite: bool,
        body: ByteStream,
    ) -> Result<Entry, DomainError>;
    async fn create_dir(&self, path: &RelativePath) -> Result<Entry, DomainError>;
    async fn rename(&self, path: &RelativePath, new_name: &FileName) -> Result<Entry, DomainError>;
    async fn move_into(&self, from: &RelativePath, to_dir: &RelativePath) -> Result<Entry, DomainError>;
}
