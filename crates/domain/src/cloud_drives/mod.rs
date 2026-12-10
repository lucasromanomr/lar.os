//! Cloud drives: online storage (Google Drive today) mounted with `rclone
//! mount` under `<files root>/Volumes/<name>`, so it shows up in Files next
//! to USB disks and network shares.
//!
//! The rules that guard the root-only parts live here as pure functions:
//! the rclone config text ([`render_config`]), the `rclone mount` arguments
//! ([`mount_args`]), the parsing of what the user pastes back after signing
//! in ([`AuthCallback`], [`OAuthToken`]), the restart policy of the mount
//! process ([`restart_delay`]) and the scrubbing of its log lines
//! ([`scrub_line`]).

mod authorizer;
mod callback;
mod cloud_drive;
mod config_store;
mod log_scrub;
mod mount_args;
mod mounter;
mod oauth_client;
mod provider;
mod rclone_config;
mod repository;
mod status;
mod supervision;
mod token;
mod url_codec;

pub use authorizer::{AuthorizationPrompt, Authorizer, PendingAuthorization};
pub use callback::{AuthCallback, authorize_link_state};
pub use cloud_drive::{CloudDrive, CloudDriveId, CloudDrivePatch, CloudDriveSpec};
pub use config_store::CloudConfigStore;
pub use log_scrub::{exit_reason, scrub_line};
pub use mount_args::{RCLONE_REMOTE, mount_args};
pub use mounter::CloudMounter;
pub use oauth_client::OAuthClient;
pub use provider::CloudProvider;
pub use rclone_config::render_config;
pub use repository::CloudDriveRepository;
pub use status::{CloudDriveStatus, StatusInputs};
pub use supervision::{ProcessState, STABLE_RUN, restart_delay};
pub use token::OAuthToken;
