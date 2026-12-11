use std::time::SystemTime;

use async_trait::async_trait;

use super::{Approval, HeldAction};
use crate::DomainError;

/// What happened when a token came back with an approval id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UseOutcome {
    /// Allowed, for this very request; now spent.
    Go,
    /// Still waiting for the owner.
    Pending,
    Denied,
    /// Unknown id, another token's, another request, already used or too old.
    Invalid,
}

/// Port: where requests for approval are kept.
#[async_trait]
pub trait ApprovalStore: Send + Sync {
    /// Records a request, or answers the one already waiting for the same token and action;
    /// the flag says whether it is new.
    async fn hold(
        &self,
        user_id: i64,
        token_id: i64,
        action: &HeldAction,
        now: SystemTime,
    ) -> Result<(Approval, bool), DomainError>;
    /// Spends approval `id` for this token and action, if it fits (atomically, once).
    async fn use_approval(
        &self,
        id: i64,
        token_id: i64,
        action: &HeldAction,
        now: SystemTime,
    ) -> Result<UseOutcome, DomainError>;
    /// The owner's latest requests, newest first.
    async fn list(&self, user_id: i64, limit: usize) -> Result<Vec<Approval>, DomainError>;
    /// Allows or denies one of the owner's pending requests still in time; `NotFound` otherwise.
    async fn decide(
        &self,
        user_id: i64,
        id: i64,
        allow: bool,
        now: SystemTime,
    ) -> Result<Approval, DomainError>;
}
