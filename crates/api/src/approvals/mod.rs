//! `/api/v1/account/approvals`: the requests one's API tokens are waiting on, and
//! [`hold_sensitive`], which holds a token's sensitive changes (and every change of a
//! token that asks first) until the owner answers, or only describes them in simulation.
//! See `docs/features/approvals.md`.

mod decide;
mod gate;
mod list;
mod sensitive;

use axum::Router;
use axum::routing::{get, post};
use lar_application::approvals::{DecideApproval, HoldAction, ListApprovals, UseApproval};
use lar_domain::approvals::{Approval, ApprovalStatus};
use serde::Serialize;
use ts_rs::TS;

pub use gate::{APPROVAL_HEADER, SimulatedDto, hold_sensitive};
pub use sensitive::sensitive;

/// Where [`routes`] are mounted. Under `/account`, so no token can answer its own request.
pub const PREFIX: &str = "/api/v1/account/approvals";

/// Use cases of the approvals feature.
#[derive(Debug, Clone)]
pub struct ApprovalsState {
    pub hold: HoldAction,
    pub use_approval: UseApproval,
    pub list: ListApprovals,
    pub decide: DecideApproval,
}

/// Routes under [`PREFIX`]; they need a browser session.
pub fn routes(state: ApprovalsState) -> Router {
    Router::new()
        .route("/", get(list::handle))
        .route("/{id}/approve", post(decide::approve))
        .route("/{id}/deny", post(decide::deny))
        .with_state(state)
}

/// Where a request stands, on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ApprovalStatusDto {
    Pending,
    Approved,
    Denied,
    Used,
    Expired,
}

impl From<ApprovalStatus> for ApprovalStatusDto {
    fn from(status: ApprovalStatus) -> Self {
        match status {
            ApprovalStatus::Pending => Self::Pending,
            ApprovalStatus::Approved => Self::Approved,
            ApprovalStatus::Denied => Self::Denied,
            ApprovalStatus::Used => Self::Used,
            ApprovalStatus::Expired => Self::Expired,
        }
    }
}

/// A change a token asked to make.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ApprovalDto {
    #[ts(type = "number")]
    pub id: i64,
    #[ts(type = "number")]
    pub token_id: i64,
    pub token_name: String,
    pub method: String,
    /// Path and query of the request.
    pub path: String,
    /// The request body, when it had one.
    pub body: Option<String>,
    pub status: ApprovalStatusDto,
    pub created_at: String,
    pub decided_at: Option<String>,
}

impl From<Approval> for ApprovalDto {
    fn from(a: Approval) -> Self {
        use crate::account::rfc3339;
        Self {
            id: a.id,
            token_id: a.token_id,
            token_name: a.token_name,
            method: a.action.method,
            path: a.action.path,
            body: a.action.body,
            status: a.status.into(),
            created_at: rfc3339(a.created_at),
            decided_at: a.decided_at.map(rfc3339),
        }
    }
}
