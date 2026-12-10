use crate::DomainError;
use crate::auth::Username;
use crate::files::RelativePath;

use super::{ConfigValue, ShareName};

/// The largest quota accepted, in GB (1 PB): beyond it is surely a typo.
pub const MAX_QUOTA_GB: u32 = 1_000_000;

/// The Time Machine destination: one SMB share Macs see as a backup disk.
/// Built only through [`TimeMachine::new`], so a saved value always holds the rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeMachine {
    enabled: bool,
    name: ShareName,
    path: RelativePath,
    quota_gb: Option<u32>,
    users: Vec<Username>,
}

impl TimeMachine {
    /// Checks the rules: the quota is 1 to [`MAX_QUOTA_GB`] when set, the path
    /// fits in the Samba config and is not the whole files root, and an enabled
    /// destination has at least one user (Time Machine never runs as a guest).
    pub fn new(
        enabled: bool,
        name: ShareName,
        path: RelativePath,
        quota_gb: Option<u32>,
        users: Vec<Username>,
    ) -> Result<Self, DomainError> {
        if let Some(q) = quota_gb
            && !(1..=MAX_QUOTA_GB).contains(&q)
        {
            return Err(DomainError::Invalid(format!(
                "the Time Machine quota must be 1 to {MAX_QUOTA_GB} GB"
            )));
        }
        if path.is_root() {
            return Err(DomainError::Invalid(
                "Time Machine needs its own folder, not the whole files root".into(),
            ));
        }
        ConfigValue::parse(path.as_str())?;
        let mut unique: Vec<Username> = Vec::with_capacity(users.len());
        for user in users {
            if !unique.contains(&user) {
                unique.push(user);
            }
        }
        if enabled && unique.is_empty() {
            return Err(DomainError::Invalid(
                "choose at least one user for Time Machine".into(),
            ));
        }
        Ok(Self {
            enabled,
            name,
            path,
            quota_gb,
            users: unique,
        })
    }

    /// True when the destination is offered on the network.
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Network name of the destination's share.
    pub fn name(&self) -> &ShareName {
        &self.name
    }

    /// Folder holding the backups, relative to the files root.
    pub fn path(&self) -> &RelativePath {
        &self.path
    }

    /// Most space the backups may take, in GB; `None` is no limit.
    pub fn quota_gb(&self) -> Option<u32> {
        self.quota_gb
    }

    /// LarOS users allowed to back up here.
    pub fn users(&self) -> &[Username] {
        &self.users
    }
}

impl Default for TimeMachine {
    /// Off, named `Time Machine`, in the `TimeMachine` folder, no quota, no users.
    fn default() -> Self {
        Self {
            enabled: false,
            name: ShareName::time_machine(),
            path: RelativePath::parse("TimeMachine").unwrap_or_default(),
            quota_gb: None,
            users: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tm(enabled: bool, path: &str, quota: Option<u32>, users: &[&str]) -> Result<TimeMachine, DomainError> {
        TimeMachine::new(
            enabled,
            ShareName::parse("Backups").unwrap(),
            RelativePath::parse(path).unwrap(),
            quota,
            users.iter().map(|u| Username::parse(u).unwrap()).collect(),
        )
    }

    #[test]
    fn default_is_off_and_valid_to_save() {
        let d = TimeMachine::default();
        assert!(!d.enabled());
        assert_eq!(d.name().as_str(), "Time Machine");
        assert_eq!(d.path().as_str(), "TimeMachine");
        assert_eq!(d.quota_gb(), None);
    }

    #[test]
    fn enabled_needs_a_user() {
        assert!(tm(true, "TM", None, &[]).is_err());
        assert!(tm(false, "TM", None, &[]).is_ok());
        assert!(tm(true, "TM", None, &["lucas"]).is_ok());
    }

    #[test]
    fn quota_must_be_sensible() {
        assert!(tm(false, "TM", Some(0), &[]).is_err());
        assert!(tm(false, "TM", Some(MAX_QUOTA_GB + 1), &[]).is_err());
        assert_eq!(tm(false, "TM", Some(500), &[]).unwrap().quota_gb(), Some(500));
    }

    #[test]
    fn needs_its_own_folder() {
        assert!(tm(false, "", None, &[]).is_err());
        assert!(tm(false, "a%H", None, &[]).is_err());
    }
}
