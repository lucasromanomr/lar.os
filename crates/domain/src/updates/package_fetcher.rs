//! Port: downloading a release package and checking its SHA-256.

use std::path::PathBuf;

use async_trait::async_trait;

use super::PackageRef;
use crate::DomainError;

/// Reports progress without blocking the async download on synchronous disk I/O.
#[async_trait]
pub trait Progress: Send {
    /// Reports a new whole percentage of the downloaded archive.
    async fn downloaded(&mut self, percent: u8) -> Result<(), DomainError>;
    /// Moves from downloading to comparing the archive checksum.
    async fn verifying(&mut self) -> Result<(), DomainError>;
}

/// Brings a package to local disk.
#[async_trait]
pub trait PackageFetcher: Send + Sync {
    /// Streams the archive to disk (never whole into memory), reporting
    /// progress, and returns its path once its SHA-256 matches the release's
    /// checksum file. A mismatch removes the file and is `update_checksum_mismatch`.
    async fn fetch(&self, package: &PackageRef, progress: &mut dyn Progress) -> Result<PathBuf, DomainError>;
}
