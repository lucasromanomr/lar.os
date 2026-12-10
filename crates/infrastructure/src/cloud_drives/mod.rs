//! Adapters of the cloud drives feature: the SQLite table, the root-only
//! rclone config files, `rclone authorize` for sign-ins, and `rclone mount`
//! run as a supervised child process.

mod helpers;
mod rclone_authorizer;
mod rclone_config_dir;
mod rclone_mounter;
mod rclone_process;
mod sqlite_cloud_drive_repository;
mod supervisor;

pub use rclone_authorizer::RcloneAuthorizer;
pub use rclone_config_dir::RcloneConfigDir;
pub use rclone_mounter::RcloneMounter;
pub use sqlite_cloud_drive_repository::SqliteCloudDriveRepository;
