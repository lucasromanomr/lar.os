//! Use cases of the remote mounts feature.
//!
//! Every action that changes the mount table (create, update, delete, mount,
//! unmount, auto-mount) runs under one async lock held by [`RemoteMountDeps`],
//! so "is it mounted?" is still true when the use case acts on the answer.
//! Listing and discovery never take the lock.

mod auto_mount;
mod create;
mod delete;
mod deps;
mod discover;
mod list;
mod mount;
mod unmount;
mod update;

#[cfg(test)]
mod fakes;

pub use auto_mount::{AutoMountOutcome, AutoMountRemotes};
pub use create::CreateRemoteMount;
pub use delete::DeleteRemoteMount;
pub use deps::{RemoteMountDeps, RemoteMountView};
pub use discover::DiscoverShares;
pub use list::{ListRemoteMounts, RemoteMountListing};
pub use mount::MountRemote;
pub use unmount::UnmountRemote;
pub use update::UpdateRemoteMount;
