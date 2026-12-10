//! Adapters of the shares feature: the SQLite store, folder lookup in the
//! files root, and Samba's tools (`testparm`, `smbcontrol`, `smbpasswd`).

mod command;
mod files_root_folders;
mod samba_conf_file;
mod smb_conf_include;
mod smbpasswd_users;
mod sqlite_share_store;
mod system_samba;

pub use files_root_folders::FilesRootFolders;
pub use samba_conf_file::SambaConfFile;
pub use smbpasswd_users::SmbpasswdUsers;
pub use sqlite_share_store::SqliteShareStore;
pub use system_samba::SystemSamba;
