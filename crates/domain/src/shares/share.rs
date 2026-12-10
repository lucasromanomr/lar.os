use crate::DomainError;
use crate::auth::Username;
use crate::files::RelativePath;

use super::{ConfigValue, ShareName};

/// Database id of a share.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShareId(pub i64);

/// What a share is, checked as a whole: built only through [`ShareSpec::new`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareSpec {
    name: ShareName,
    path: RelativePath,
    read_only: bool,
    guest_access: bool,
    users: Vec<Username>,
}

impl ShareSpec {
    /// Checks the rules that need several fields at once:
    /// - the path can be written into the Samba config (see [`ConfigValue`]);
    /// - without guest access, at least one user must be allowed, or nobody could connect;
    /// - users are kept once each, in the order given.
    pub fn new(
        name: ShareName,
        path: RelativePath,
        read_only: bool,
        guest_access: bool,
        users: Vec<Username>,
    ) -> Result<Self, DomainError> {
        if !path.is_root() {
            ConfigValue::parse(path.as_str())?;
        }
        let mut unique: Vec<Username> = Vec::with_capacity(users.len());
        for user in users {
            if !unique.contains(&user) {
                unique.push(user);
            }
        }
        if !guest_access && unique.is_empty() {
            return Err(DomainError::Invalid(
                "choose at least one user, or allow guest access".into(),
            ));
        }
        Ok(Self {
            name,
            path,
            read_only,
            guest_access,
            users: unique,
        })
    }

    /// Network name of the share.
    pub fn name(&self) -> &ShareName {
        &self.name
    }

    /// Folder shared, relative to the files root (the empty path is the root itself).
    pub fn path(&self) -> &RelativePath {
        &self.path
    }

    /// True when nobody can write through the share.
    pub fn read_only(&self) -> bool {
        self.read_only
    }

    /// True when anyone on the LAN can read the share without a password.
    /// Guests never write; listed users still sign in to write.
    pub fn guest_access(&self) -> bool {
        self.guest_access
    }

    /// LarOS users allowed to sign in to the share.
    pub fn users(&self) -> &[Username] {
        &self.users
    }
}

/// A saved share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Share {
    pub id: ShareId,
    pub spec: ShareSpec,
}

/// A partial change of a share: only the fields set change.
#[derive(Debug, Clone, Default)]
pub struct SharePatch {
    pub name: Option<ShareName>,
    pub path: Option<RelativePath>,
    pub read_only: Option<bool>,
    pub guest_access: Option<bool>,
    pub users: Option<Vec<Username>>,
}

impl SharePatch {
    /// The share as it would be after this patch, checked again as a whole.
    pub fn apply_to(self, current: &ShareSpec) -> Result<ShareSpec, DomainError> {
        ShareSpec::new(
            self.name.unwrap_or_else(|| current.name.clone()),
            self.path.unwrap_or_else(|| current.path.clone()),
            self.read_only.unwrap_or(current.read_only),
            self.guest_access.unwrap_or(current.guest_access),
            self.users.unwrap_or_else(|| current.users.clone()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(name: &str) -> Username {
        Username::parse(name).unwrap()
    }

    fn spec(guest: bool, users: &[&str]) -> Result<ShareSpec, DomainError> {
        ShareSpec::new(
            ShareName::parse("Media").unwrap(),
            RelativePath::parse("Media").unwrap(),
            false,
            guest,
            users.iter().map(|u| user(u)).collect(),
        )
    }

    #[test]
    fn needs_a_user_unless_guests_may_read() {
        assert!(spec(false, &[]).is_err());
        assert!(spec(true, &[]).is_ok());
        assert!(spec(false, &["lucas"]).is_ok());
    }

    #[test]
    fn keeps_each_user_once_in_order() {
        let s = spec(false, &["ana", "lucas", "ana"]).unwrap();
        assert_eq!(s.users(), [user("ana"), user("lucas")]);
    }

    #[test]
    fn refuses_paths_that_cannot_go_into_the_config() {
        let bad = ShareSpec::new(
            ShareName::parse("Media").unwrap(),
            RelativePath::parse("a%U").unwrap(),
            false,
            true,
            vec![],
        );
        assert!(bad.is_err());
        let root = ShareSpec::new(
            ShareName::parse("All").unwrap(),
            RelativePath::root(),
            true,
            true,
            vec![],
        );
        assert!(root.is_ok(), "the whole files root can be shared");
    }

    #[test]
    fn patch_changes_only_what_it_carries_and_rechecks() {
        let current = spec(false, &["lucas"]).unwrap();
        let changed = SharePatch {
            read_only: Some(true),
            ..SharePatch::default()
        }
        .apply_to(&current)
        .unwrap();
        assert!(changed.read_only());
        assert_eq!(changed.name(), current.name());
        assert_eq!(changed.users(), current.users());

        let emptied = SharePatch {
            users: Some(vec![]),
            ..SharePatch::default()
        };
        assert!(emptied.apply_to(&current).is_err());
    }
}
