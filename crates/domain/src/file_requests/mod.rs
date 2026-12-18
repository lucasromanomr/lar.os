//! Rules for expiring, write-only inboxes in Files.

use crate::{
    DomainError,
    files::{ByteStream, FileName},
    share_links::ShareToken,
};
use async_trait::async_trait;

/// Small, private inboxes must also bound the number of tiny files.
pub const MAX_FILES: i64 = 500;

/// The administrator's choices, expressed in seconds and bytes.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub lifetime: i64,
    pub total: i64,
    pub per_file: i64,
}

impl Limits {
    /// Reject invalid or unbounded requests before creating an inbox.
    pub fn validate(self) -> Result<Self, DomainError> {
        const GIB: i64 = 1 << 30;
        if !(1..=30 * 86400).contains(&self.lifetime)
            || !(1..=10 * GIB).contains(&self.total)
            || !(1..=GIB.min(self.total)).contains(&self.per_file)
        {
            return Err(DomainError::Invalid("invalid file request limits".into()));
        }
        Ok(self)
    }
}

/// Private state. The inbox is identified by the folder created for it.
#[derive(Clone, Debug)]
pub struct FileRequest {
    pub id: i64,
    pub folder: FileName,
    pub identity: String,
    pub expires_at: i64,
    pub total: i64,
    pub per_file: i64,
    pub used: i64,
    pub received: i64,
}

impl FileRequest {
    /// A closed request never reveals why it cannot receive a file.
    pub fn active(&self, now: i64) -> bool {
        self.expires_at > now && self.used < self.total && self.received < MAX_FILES
    }

    /// Include this process's transfers that have yet to publish.
    pub fn check(&self, size: i64, pending: i64, count: i64) -> Result<(), DomainError> {
        if !(1..=self.per_file).contains(&size) {
            return Err(DomainError::invalid("file_request_size", "invalid file size"));
        }
        if size > self.total - self.used - pending || self.received + count >= MAX_FILES {
            return Err(DomainError::conflict(
                "file_request_full",
                "request quota exceeded",
            ));
        }
        Ok(())
    }
}

/// Public input must be one visible file name, with space for a random prefix.
pub fn incoming_name(name: &str) -> Result<FileName, DomainError> {
    if name.starts_with('.')
        || name.len() > 238
        || name.contains('\\')
        || name.chars().any(char::is_control)
        || name.trim().is_empty()
    {
        return Err(DomainError::Invalid("invalid upload name".into()));
    }
    FileName::parse(name)
}

/// Uniform public answer for absent and closed requests.
pub fn missing() -> DomainError {
    DomainError::NotFound("file request".into())
}

/// Private storage of the request metadata and the corresponding inboxes.
#[async_trait]
pub trait RequestStore: Send + Sync {
    /// Create a new inbox and store only the token digest.
    async fn create(
        &self,
        token: &ShareToken,
        limits: Limits,
        expires: i64,
    ) -> Result<FileRequest, DomainError>;
    /// Owner view, newest first.
    async fn list(&self) -> Result<Vec<FileRequest>, DomainError>;
    /// Remove the capability without deleting received files.
    async fn revoke(&self, id: i64) -> Result<(), DomainError>;
    /// Look up a capability by its digest.
    async fn find(&self, token: &ShareToken) -> Result<FileRequest, DomainError>;
    /// Stage the stream, then charge quota conditionally and publish a new file.
    async fn deliver(
        &self,
        request: &FileRequest,
        name: FileName,
        size: i64,
        body: ByteStream,
    ) -> Result<(), DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_request_limits_and_names_are_bounded() {
        let valid = Limits {
            lifetime: 86400,
            total: 100,
            per_file: 50,
        };
        assert!(valid.validate().is_ok());
        for limits in [
            Limits { lifetime: 0, ..valid },
            Limits {
                lifetime: 2592001,
                ..valid
            },
            Limits {
                per_file: 101,
                ..valid
            },
            Limits {
                total: i64::MAX,
                ..valid
            },
        ] {
            assert!(limits.validate().is_err());
        }
        for name in [
            "",
            "  ",
            ".config",
            "a/b",
            "a\\b",
            "x\n",
            "../x",
            &"a".repeat(239),
        ] {
            assert!(incoming_name(name).is_err());
        }
        assert!(incoming_name("a report.pdf").is_ok());
    }
}
