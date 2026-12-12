//! Logical size of a member home, independent of disk quotas and ownership.
use crate::DomainError;
use crate::auth::Username;
use crate::files::TreeInfo;
use async_trait::async_trait;

/// Cached information for one account, including its optional alert.
#[derive(Clone, Debug)]
pub struct HomeSize {
    pub user: i64,
    pub username: Username,
    pub limit_mib: Option<i64>,
    pub bytes: Option<i64>,
    pub partial: bool,
    pub sampled_at: Option<i64>,
}

/// Only a complete measurement below the threshold rearms a previous warning.
pub fn warning_due(info: TreeInfo, limit_mib: Option<i64>, warned: bool) -> bool {
    limit_mib.is_some_and(|mib| info.bytes >= mib.unsigned_abs() * 1_048_576 || (info.truncated && warned))
}

/// Durable thresholds and latest estimates. A missing member must never become a new row.
#[async_trait]
pub trait HomeSizes: Send + Sync {
    async fn read(&self, member: Option<i64>) -> Result<Vec<HomeSize>, DomainError>;
    async fn configure(&self, member: i64, limit_mib: Option<i64>) -> Result<(), DomainError>;
    /// Returns true only on a threshold crossing.
    async fn record(&self, member: i64, info: TreeInfo) -> Result<bool, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_truncated_estimate_cannot_rearm_or_invent_an_alert() {
        let mut sample = TreeInfo {
            bytes: 500,
            truncated: true,
            ..Default::default()
        };
        assert!(warning_due(sample, Some(1), true));
        assert!(!warning_due(sample, Some(1), false));
        sample.truncated = false;
        assert!(!warning_due(sample, Some(1), true));
        sample.bytes = 1_048_576;
        assert!(warning_due(sample, Some(1), false));
        assert!(!warning_due(sample, None, true));
    }
}
