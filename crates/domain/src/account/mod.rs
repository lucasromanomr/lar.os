//! The signed-in person's own account: profile (display name, avatar), password
//! change and the list of their open sessions. Who may sign in lives in `auth`.

mod account_store;
mod avatar;
mod display_name;
mod profile;
mod session_client;
mod session_directory;
mod session_info;

pub use account_store::AccountStore;
pub use avatar::{Avatar, AvatarKind};
pub use display_name::DisplayName;
pub use profile::Profile;
pub use session_client::SessionClient;
pub use session_directory::SessionDirectory;
pub use session_info::SessionInfo;
