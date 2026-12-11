use std::time::SystemTime;

use super::{APPROVAL_WINDOW, HeldAction};

/// Where a request for approval stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalStatus {
    /// Waiting for the owner.
    Pending,
    /// Allowed; the token may now repeat the request once.
    Approved,
    Denied,
    /// Allowed and done.
    Used,
    /// Nobody answered in time, or the allowed request was not repeated in time.
    Expired,
}

impl ApprovalStatus {
    /// The stored and wire form.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Denied => "denied",
            Self::Used => "used",
            Self::Expired => "expired",
        }
    }

    /// Reads the stored form; unknown text reads as expired, which allows nothing.
    pub fn parse(value: &str) -> Self {
        match value {
            "pending" => Self::Pending,
            "approved" => Self::Approved,
            "denied" => Self::Denied,
            "used" => Self::Used,
            _ => Self::Expired,
        }
    }
}

/// A sensitive request a token made, waiting for (or past) its owner's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approval {
    pub id: i64,
    pub user_id: i64,
    pub token_id: i64,
    /// The token's name at the time, so the person knows who asks.
    pub token_name: String,
    pub action: HeldAction,
    /// As stored; read [`Approval::status_at`] for the status that counts.
    pub status: ApprovalStatus,
    pub created_at: SystemTime,
    pub decided_at: Option<SystemTime>,
}

impl Approval {
    /// The status at `now`: a pending request or an unused approval older than
    /// [`APPROVAL_WINDOW`] has expired.
    pub fn status_at(&self, now: SystemTime) -> ApprovalStatus {
        let since = |t: SystemTime| now.duration_since(t).unwrap_or_default();
        match self.status {
            ApprovalStatus::Pending if since(self.created_at) >= APPROVAL_WINDOW => ApprovalStatus::Expired,
            ApprovalStatus::Approved if self.decided_at.is_none_or(|d| since(d) >= APPROVAL_WINDOW) => {
                ApprovalStatus::Expired
            }
            status => status,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn approval(status: ApprovalStatus, decided: Option<u64>) -> Approval {
        let at = |s: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(s);
        Approval {
            id: 1,
            user_id: 1,
            token_id: 1,
            token_name: "Claude".into(),
            action: HeldAction::new("DELETE", "/api/v1/apps/x", b""),
            status,
            created_at: at(1000),
            decided_at: decided.map(at),
        }
    }

    #[test]
    fn requests_and_approvals_expire() {
        let at = |s: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(s);
        let pending = approval(ApprovalStatus::Pending, None);
        assert_eq!(pending.status_at(at(1599)), ApprovalStatus::Pending);
        assert_eq!(pending.status_at(at(1600)), ApprovalStatus::Expired);
        let approved = approval(ApprovalStatus::Approved, Some(1500));
        assert_eq!(approved.status_at(at(2099)), ApprovalStatus::Approved);
        assert_eq!(approved.status_at(at(2100)), ApprovalStatus::Expired);
        assert_eq!(
            approval(ApprovalStatus::Denied, Some(1100)).status_at(at(9999)),
            ApprovalStatus::Denied
        );
        assert_eq!(ApprovalStatus::parse("weird"), ApprovalStatus::Expired);
    }
}
