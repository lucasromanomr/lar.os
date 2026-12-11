//! Port: handing an unpacked package to the system installer.

use std::path::Path;

use async_trait::async_trait;

use super::InstallProgress;
use crate::DomainError;

/// Runs the package's `install.sh --upgrade` outside LarOS's own service.
#[async_trait]
pub trait UpdateInstaller: Send + Sync {
    /// `Ok` when this LarOS can install updates at all; otherwise
    /// `update_not_installable` (a development run, no systemd).
    async fn ensure_installable(&self) -> Result<(), DomainError>;
    /// Starts the installer of the unpacked package in `dir` and returns once
    /// it runs on its own; it restarts LarOS when done.
    async fn start(&self, dir: &Path, progress: &InstallProgress) -> Result<(), DomainError>;
}
