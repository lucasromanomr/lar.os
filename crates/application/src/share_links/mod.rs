//! Share-link use cases: the owner's (create, list, revoke) and the public
//! ones a visitor reaches with only the token (open, unlock, list, download).

mod access;
mod attempts;
mod create_share_link;
mod delete_share_link;
mod download_shared;
mod list_share_links;
mod list_shared_folder;
mod open_share;
mod unlock_share;

#[cfg(test)]
mod fakes;

pub use access::ShareAccess;
pub use create_share_link::{CreateShareLink, CreatedShareLink};
pub use delete_share_link::DeleteShareLink;
pub use download_shared::DownloadShared;
pub use list_share_links::{ListShareLinks, ListedShareLink};
pub use list_shared_folder::ListSharedFolder;
pub use open_share::{OpenShare, SharedItem};
pub use unlock_share::UnlockShare;
