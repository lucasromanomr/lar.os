//! Host-bound sessions derived from an authenticated LarOS browser session.

use std::time::SystemTime;

use async_trait::async_trait;

use super::Hostname;
use crate::DomainError;
use crate::auth::{SessionDigest, User};

/// The routing change and app identity associated with a gate exchange.
#[derive(Debug, Clone, Copy)]
pub struct GateSessionBinding<'a> {
    /// Directory revision checked atomically when a ticket is exchanged.
    pub revision: i64,
    /// Installed app id when the target belongs to a currently installed app.
    pub app_id: Option<&'a str>,
}

/// Storage for tunnel gate sessions, independently of ordinary login sessions.
#[async_trait]
pub trait GateSessionStore: Send + Sync {
    /// Saves a token digest only if its parent still exists and is unexpired.
    async fn create(
        &self,
        token: &SessionDigest,
        host: &Hostname,
        parent: &SessionDigest,
        binding: GateSessionBinding<'_>,
        now: SystemTime,
    ) -> Result<bool, DomainError>;

    /// Finds the parent's current user while the gate host and parent are valid.
    async fn find_user(
        &self,
        token: &SessionDigest,
        host: &Hostname,
        app_id: Option<&str>,
        now: SystemTime,
    ) -> Result<Option<User>, DomainError>;

    /// Ends the gate sign-in on this host, identified by one of its issued tokens.
    async fn delete(&self, token: &SessionDigest, host: &Hostname) -> Result<(), DomainError>;
}
