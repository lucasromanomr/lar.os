//! Use cases of the Docker space page: the overview, the preview, the cleanup
//! and the weekly cleanup of unused images (`docs/features/docker-space.md`).

mod carry_out;
mod clean_docker_space;
#[cfg(test)]
mod fakes;
mod get_auto_clean;
mod get_docker_space;
mod installed_images;
mod preview_cleanup;
mod run_auto_clean;
mod set_auto_clean;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lar_domain::apps::{AppFiles, AppRepository, AppSettingsRepository};
use lar_domain::docker_space::DockerSpace;

pub use clean_docker_space::CleanDockerSpace;
pub use get_auto_clean::GetAutoClean;
pub use get_docker_space::GetDockerSpace;
pub use preview_cleanup::PreviewCleanup;
pub use run_auto_clean::RunAutoClean;
pub use set_auto_clean::SetAutoClean;

/// The ports the Docker space use cases read: Docker itself, and the apps
/// records that say which images and projects must stay.
#[derive(Clone)]
pub struct DockerSpaceDeps {
    pub space: Arc<dyn DockerSpace>,
    pub apps: Arc<dyn AppRepository>,
    pub files: Arc<dyn AppFiles>,
    pub settings: Arc<dyn AppSettingsRepository>,
    /// Shared by every cleanup, manual or weekly, so only one runs at a time.
    pub running: Arc<CleanupLock>,
}

impl std::fmt::Debug for DockerSpaceDeps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DockerSpaceDeps").finish_non_exhaustive()
    }
}

/// Marks a cleanup in progress.
#[derive(Debug, Default)]
pub struct CleanupLock(AtomicBool);

impl CleanupLock {
    /// The lock while a cleanup runs, or `None` when one already does.
    fn try_hold(&self) -> Option<CleanupGuard<'_>> {
        self.0
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
            .then_some(CleanupGuard(self))
    }
}

/// Frees the lock when dropped, also when the cleanup's future is dropped midway.
struct CleanupGuard<'a>(&'a CleanupLock);

impl Drop for CleanupGuard<'_> {
    fn drop(&mut self) {
        self.0.0.store(false, Ordering::Release);
    }
}
