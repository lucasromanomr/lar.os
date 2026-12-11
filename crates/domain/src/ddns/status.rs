use std::net::IpAddr;

/// Even with no change, the name is sent again once a day: some providers drop names that are
/// never updated, and it repairs a record someone edited by hand.
pub const REFRESH_SECONDS: i64 = 24 * 60 * 60;

/// How the last attempts went.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DdnsStatus {
    /// The address the provider last accepted.
    pub ip: Option<IpAddr>,
    /// When it was last accepted (Unix seconds).
    pub updated_at: Option<i64>,
    /// When the public address was last looked at.
    pub checked_at: Option<i64>,
    /// Why the last attempt failed; `None` after a success.
    pub error: Option<String>,
}

impl DdnsStatus {
    /// Whether the provider must hear from us: a new address, a failed last try, or a day of quiet.
    pub fn needs_update(&self, ip: IpAddr, now: i64) -> bool {
        self.ip != Some(ip)
            || self.error.is_some()
            || self.updated_at.is_none_or(|at| now - at >= REFRESH_SECONDS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_on_change_failure_or_after_a_day() {
        let ip: IpAddr = "203.0.113.7".parse().unwrap();
        let fresh = DdnsStatus {
            ip: Some(ip),
            updated_at: Some(1000),
            checked_at: Some(1000),
            error: None,
        };
        assert!(!fresh.needs_update(ip, 2000));
        assert!(fresh.needs_update("203.0.113.8".parse().unwrap(), 2000));
        assert!(fresh.needs_update(ip, 1000 + REFRESH_SECONDS));
        assert!(
            DdnsStatus {
                error: Some("x".into()),
                ..fresh.clone()
            }
            .needs_update(ip, 2000)
        );
        assert!(DdnsStatus::default().needs_update(ip, 0));
    }
}
