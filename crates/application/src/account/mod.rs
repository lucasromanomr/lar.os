//! Use cases of the signed-in person's own account: profile, avatar, password and sessions.

mod change_password;
mod get_avatar;
mod get_profile;
mod list_sessions;
mod revoke_other_sessions;
mod revoke_session;
mod set_avatar;
mod touch_session;
mod update_profile;

#[cfg(test)]
pub(crate) mod fakes;

pub use change_password::ChangePassword;
pub use get_avatar::GetAvatar;
pub use get_profile::GetProfile;
pub use list_sessions::ListSessions;
pub use revoke_other_sessions::RevokeOtherSessions;
pub use revoke_session::RevokeSession;
pub use set_avatar::SetAvatar;
pub use touch_session::TouchSession;
pub use update_profile::UpdateProfile;
