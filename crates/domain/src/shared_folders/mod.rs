//! Folders an administrator shares with a member, read-only or read and write
//! (`docs/features/shared-folders.md`).

mod folder_grant;
mod folder_grant_store;

pub use folder_grant::{FolderGrant, MAX_FOLDER_GRANTS, NewFolderGrant, check_grants};
pub use folder_grant_store::FolderGrantStore;
