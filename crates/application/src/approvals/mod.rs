//! Use cases of approvals: hold a token's sensitive change, let it through once allowed,
//! and let the owner see and answer the requests.

mod decide_approval;
#[cfg(test)]
pub(crate) mod fakes;
mod hold_action;
mod list_approvals;
mod use_approval;

pub use decide_approval::DecideApproval;
pub use hold_action::HoldAction;
pub use list_approvals::ListApprovals;
pub use use_approval::UseApproval;
