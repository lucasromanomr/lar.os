//! Port: downloading a release package and checking its SHA-256.

use std::path::PathBuf;

use async_trait::async_trait;

use super::PackageRef;
use crate::DomainError;

/// Called with the share downloaded so far, from 0 to 1.
pub type Progress = dyn Fn(f64) + Send + Sync;

/// Brings a package to local disk.
#[async_trait]
pub trait PackageFetcher: Send + Sync {
    /// Streams the archive to disk (never whole into memory), reporting
    /// progress, and returns its path once its SHA-256 matches the release's
    /// checksum file. A mismatch removes the file and is `update_checksum_mismatch`.
    async fn fetch(&self, package: &PackageRef, progress: &Progress) -> Result<PathBuf, DomainError>;
}
