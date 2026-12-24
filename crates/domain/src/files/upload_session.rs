//! Resumable uploads: a large file arrives in parts, and a part lost to a dropped connection is
//! sent again from where the server stopped, instead of starting the whole file over.

use std::path::PathBuf;

use async_trait::async_trait;

use super::{ByteStream, FileName, RelativePath};
use crate::DomainError;

/// Opaque id of an upload in progress: 32 lowercase hex characters (16 random bytes).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UploadId(String);

impl UploadId {
    /// Accepts only the server's own format, so an id can never name a path.
    pub fn parse(text: &str) -> Result<Self, DomainError> {
        let valid = text.len() == 32
            && text
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if valid {
            Ok(Self(text.to_owned()))
        } else {
            Err(DomainError::NotFound(format!("upload {text}")))
        }
    }

    /// The id as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Where a resumable upload goes once complete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadTarget {
    pub dir: RelativePath,
    pub name: FileName,
    /// Total bytes the client announced; the upload is done when that many arrived.
    pub size: u64,
    pub overwrite: bool,
}

/// An upload in progress and how much of it the server has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadSession {
    pub id: UploadId,
    pub target: UploadTarget,
    /// Bytes stored so far; the next part must start here.
    pub received: u64,
}

impl UploadSession {
    /// Whether every announced byte has arrived.
    pub fn is_complete(&self) -> bool {
        self.received >= self.target.size
    }
}

/// Port: the bytes of unfinished uploads, kept outside the files root until they are complete.
#[async_trait]
pub trait UploadSessions: Send + Sync {
    /// Opens an empty upload for `target`.
    async fn create(&self, target: UploadTarget) -> Result<UploadSession, DomainError>;
    /// The upload and how much of it arrived; `NotFound` once finished, cancelled or expired.
    async fn get(&self, id: &UploadId) -> Result<UploadSession, DomainError>;
    /// Adds `body` at `offset`, which must equal `received` (`Conflict` `upload_offset`
    /// otherwise). A part that would go past the announced size is refused and dropped.
    async fn append(
        &self,
        id: &UploadId,
        offset: u64,
        body: ByteStream,
    ) -> Result<UploadSession, DomainError>;
    /// Reads back everything received, to move it into place.
    async fn read(&self, id: &UploadId) -> Result<ByteStream, DomainError>;
    /// Where the bytes are on disk, when they are in a file of their own.
    async fn staged(&self, _id: &UploadId) -> Option<PathBuf> {
        None
    }
    /// Forgets the upload and deletes its bytes; nothing happens when it is already gone.
    async fn remove(&self, id: &UploadId) -> Result<(), DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_strict_hex() {
        assert!(UploadId::parse("0123456789abcdef0123456789abcdef").is_ok());
        for bad in [
            "",
            "../etc/passwd",
            "0123456789ABCDEF0123456789ABCDEF",
            "0123456789abcdef0123456789abcde",
        ] {
            assert!(
                matches!(UploadId::parse(bad), Err(DomainError::NotFound(_))),
                "{bad}"
            );
        }
    }
}
