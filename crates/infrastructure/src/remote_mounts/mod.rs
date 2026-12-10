//! Adapters of the remote mounts feature: `mount`/`umount` for CIFS and NFS,
//! the root-only credentials file, `/proc/self/mountinfo`, the SQLite table
//! and share discovery with `smbclient` / `showmount`.

mod command_share_browser;
mod credentials_file;
mod mountinfo;
mod share_listing;
mod sqlite_remote_mount_repository;
mod system_network_mounter;

pub use command_share_browser::CommandShareBrowser;
pub use credentials_file::CredentialsDir;
pub use mountinfo::ProcMountTable;
pub use sqlite_remote_mount_repository::SqliteRemoteMountRepository;
pub use system_network_mounter::SystemNetworkMounter;
