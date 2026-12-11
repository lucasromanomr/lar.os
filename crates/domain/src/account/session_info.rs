use std::time::SystemTime;

use super::SessionClient;

/// One open session of a user, as listed in their account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionInfo {
    /// Stable id to end it with; never the token or its hash.
    pub id: i64,
    pub created_at: SystemTime,
    /// Last request seen, to the minute.
    pub last_seen_at: SystemTime,
    pub expires_at: SystemTime,
    pub client: SessionClient,
    /// Whether it is the session asking.
    pub current: bool,
}
