//! Use cases of the cloud drives feature.
//!
//! Every action that mounts, unmounts or rewrites a drive (create aside,
//! which only saves) runs under one async lock held by [`CloudDriveDeps`],
//! so "is it mounted?" is still true when the use case acts on it. Sign-ins
//! are tracked separately: at most one runs at a time, because rclone waits
//! for the provider's answer on a fixed local port.

mod auto_mount;
mod create;
mod delete;
mod deps;
mod finish_sign_in;
mod list;
mod mount;
mod sign_in;
mod start_sign_in;
mod unmount;
mod update;

#[cfg(test)]
mod fakes;

pub use auto_mount::{AutoMountCloudDrives, CloudAutoMountOutcome};
pub use create::{CreateCloudDrive, CreatedCloudDrive};
pub use delete::DeleteCloudDrive;
pub use deps::{CloudDriveDeps, CloudDriveView};
pub use finish_sign_in::{FinishSignIn, SignInAnswer};
pub use list::{CloudDriveListing, ListCloudDrives};
pub use mount::MountCloudDrive;
pub use start_sign_in::StartSignIn;
pub use unmount::UnmountCloudDrive;
pub use update::UpdateCloudDrive;
