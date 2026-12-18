use std::time::SystemTime;

use super::{ApiTokenName, ApiTokenScope, ApiTokenSecret};

/// How a token's changes are handled, on top of its scope.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ApiTokenOptions {
    /// Changes are never made: LarOS answers what it would have done (dry run).
    pub simulate: bool,
    /// Every change waits for the owner's approval, not only the sensitive ones.
    pub confirm_all: bool,
    /// Sensitive changes go through without the owner's approval. Off by default: the owner
    /// turns it on only for a token they trust with deletions and machine changes.
    /// `confirm_all` wins over it.
    pub skip_approval: bool,
}

/// A token as its owner sees it in the list. The secret is never part of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiToken {
    pub id: i64,
    pub name: ApiTokenName,
    pub scope: ApiTokenScope,
    pub options: ApiTokenOptions,
    /// Last four characters of the secret, to tell tokens apart.
    pub hint: String,
    pub created_at: SystemTime,
    /// `None`: lasts until revoked.
    pub expires_at: Option<SystemTime>,
    pub last_used_at: Option<SystemTime>,
}

impl ApiToken {
    /// Whether the token no longer works at `now`.
    pub fn expired(&self, now: SystemTime) -> bool {
        self.expires_at.is_some_and(|at| at <= now)
    }
}

/// What the store needs to save a new token.
#[derive(Debug)]
pub struct NewApiToken {
    pub user_id: i64,
    pub name: ApiTokenName,
    pub scope: ApiTokenScope,
    pub options: ApiTokenOptions,
    pub secret: ApiTokenSecret,
    pub created_at: SystemTime,
    pub expires_at: Option<SystemTime>,
}

/// Which token a request came with: the API narrows the owner's rights by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApiTokenGrant {
    pub token_id: i64,
    pub scope: ApiTokenScope,
    pub options: ApiTokenOptions,
}
