//! Adapters of LarOS's own updates: the GitHub release feed, the package
//! download, the safe unpack and the detached installer.

mod file_install_journal;
mod github_rate_limit;
mod github_release_feed;
mod http;
mod http_package_fetcher;
mod systemd_installer;
mod tar_package_unpacker;
mod web_directory;

pub use file_install_journal::FileInstallJournal;
pub use github_release_feed::GithubReleaseFeed;
pub use http_package_fetcher::HttpPackageFetcher;
pub use systemd_installer::SystemdInstaller;
pub use tar_package_unpacker::TarPackageUnpacker;
pub use web_directory::WebDirectory;
