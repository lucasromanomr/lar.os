//! Updates of LarOS itself from its GitHub releases (`docs/features/updates.md`):
//! versions, releases per channel, the package contract, the night window and
//! the ports behind the network, the disk and the installer.

mod codes;
mod install_progress;
mod package;
mod package_fetcher;
mod package_unpacker;
mod release;
mod release_feed;
mod repo;
mod state;
mod update_installer;
mod version;
mod web;
mod window;

pub use codes::UpdateError;
pub use install_progress::{InstallJournal, InstallLogLine, InstallOutcome, InstallProgress, InstallStep};
pub use package::{DeltaRef, PackageRef, arch_name, parse_checksum};
pub use package_fetcher::{PackageFetcher, Progress};
pub use package_unpacker::PackageUnpacker;
pub use release::{LatestReleases, MAX_NOTES_CHARS, Release, ReleaseAsset, truncate_notes};
pub use release_feed::ReleaseFeed;
pub use repo::UpdateRepo;
pub use state::{INSTALL_TIMEOUT, UpdateState, install_timed_out};
pub use update_installer::UpdateInstaller;
pub use version::Version;
pub use web::{WebInstaller, web_offer};
pub use window::{auto_install_due, in_install_window};
