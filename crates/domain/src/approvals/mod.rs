//! Approvals: a sensitive change asked for by an API token (an AI agent, a script) waits
//! until its owner allows it on the LarOS screen. See `docs/features/approvals.md`.

mod approval;
mod approval_store;
mod held_action;
mod redaction;

pub use approval::{Approval, ApprovalStatus};
pub use approval_store::{ApprovalStore, UseOutcome};
pub use held_action::HeldAction;

use std::time::Duration;

/// How long a request waits for an answer, and how long an allowed one stays usable.
pub const APPROVAL_WINDOW: Duration = Duration::from_secs(10 * 60);
