use std::time::SystemTime;

use super::DisplayName;
use crate::auth::Username;

/// What a user shows of themselves: login name, optional display name and avatar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub user_id: i64,
    pub username: Username,
    pub display_name: Option<DisplayName>,
    /// When the avatar last changed, `None` without one. Lets the UI bust its image cache.
    pub avatar_updated_at: Option<SystemTime>,
    pub created_at: SystemTime,
}
