//! Network shares: folders of the files root offered on the LAN over SMB
//! (Samba), plus one Time Machine destination for Macs.
//!
//! LarOS owns a single Samba include file and renders it entirely from its
//! database ([`render_config`]). The only change it makes to Samba's own
//! `smb.conf` is adding the `include =` line for that file ([`with_include`]).

mod changed_sections;
mod config_value;
mod include_check;
mod include_setup;
mod main_conf;
mod render;
mod samba_config;
mod samba_service;
mod samba_users;
mod share;
mod share_folders;
mod share_name;
mod share_store;
mod smb_password;
mod smb_user;
mod time_machine;

pub use changed_sections::changed_sections;
pub use config_value::ConfigValue;
pub use include_check::includes_file;
pub use include_setup::with_include;
pub use render::{ResolvedShare, ResolvedTimeMachine, render_config};
pub use samba_config::{IncludeChange, SambaConfig};
pub use samba_service::{SambaService, SambaSetup, SambaStatus};
pub use samba_users::SambaUsers;
pub use share::{Share, ShareId, SharePatch, ShareSpec};
pub use share_folders::ShareFolders;
pub use share_name::ShareName;
pub use share_store::ShareStore;
pub use smb_password::SmbPassword;
pub use smb_user::ensure_smb_user;
pub use time_machine::{MAX_QUOTA_GB, TimeMachine};
