//! Use cases of LarOS's own updates: the status, a check, an install and the
//! nightly automatic install (`docs/features/updates.md`).

mod auto_install_update;
mod check_for_updates;
#[cfg(test)]
mod fakes;
mod get_install_progress;
mod get_update_status;
mod install_run;
mod install_update;
mod install_web;
mod status;
mod tracker;

use std::sync::Arc;

use lar_domain::auth::Clock;
use lar_domain::power::LocalOffset;
use lar_domain::settings::SettingsStore;
use lar_domain::updates::{PackageFetcher, PackageUnpacker, ReleaseFeed, UpdateError, Version};

pub use auto_install_update::AutoInstallUpdate;
pub use check_for_updates::CheckForUpdates;
pub use get_install_progress::GetInstallProgress;
pub use get_update_status::GetUpdateStatus;
pub use install_update::{InstallUpdate, PendingInstall};
pub use install_web::InstallWeb;
pub use status::{UpdateStatus, WebStatus};
pub use tracker::UpdateTracker;

/// The ports and shared state every updates use case reads.
#[derive(Clone)]
pub struct UpdatesDeps {
    /// `None` when `LAR_UPDATE_REPO` is empty: updates are off.
    pub feed: Option<Arc<dyn ReleaseFeed>>,
    /// Only present for the standard web directory.
    pub web: Option<Arc<dyn lar_domain::updates::WebInstaller>>,
    pub fetcher: Arc<dyn PackageFetcher>,
    pub unpacker: Arc<dyn PackageUnpacker>,
    /// The persisted install state and action log.
    pub journal: Arc<dyn lar_domain::updates::InstallJournal>,
    pub installer: Arc<dyn lar_domain::updates::UpdateInstaller>,
    /// Channel and the automatic-install switch live with the settings.
    pub settings: Arc<dyn SettingsStore>,
    pub clock: Arc<dyn Clock>,
    /// The machine's offset, for the night window.
    pub offset: Arc<dyn LocalOffset>,
    /// Shared by every use case: what the updater does and what it last found.
    pub tracker: UpdateTracker,
    /// The running version.
    pub current: Version,
    /// The package name's processor part (`aarch64`, `x86_64`).
    pub arch: String,
}

impl std::fmt::Debug for UpdatesDeps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdatesDeps")
            .field("enabled", &self.feed.is_some())
            .field("current", &self.current)
            .field("arch", &self.arch)
            .finish_non_exhaustive()
    }
}

impl UpdatesDeps {
    /// The feed, or `updates_disabled`.
    fn feed(&self) -> Result<&Arc<dyn ReleaseFeed>, lar_domain::DomainError> {
        self.feed.as_ref().ok_or_else(UpdateError::disabled)
    }
}
