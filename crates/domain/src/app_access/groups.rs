//! Membership and app assignments saved together.
use super::GrantedApps;
use crate::DomainError;
use async_trait::async_trait;
use std::collections::BTreeSet;

/// One explicit group, with optimistically versioned edits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessGroup {
    pub id: Option<i64>,
    pub revision: i64,
    pub name: String,
    pub members: BTreeSet<i64>,
    pub apps: GrantedApps,
}

impl AccessGroup {
    /// Validate a complete change before it reaches storage.
    pub fn parse(
        id: Option<i64>,
        revision: i64,
        name: &str,
        users: &[i64],
        apps: &[String],
    ) -> Result<Self, DomainError> {
        let name = name.trim();
        if !matches!((id, revision), (None, 0) | (Some(1..), 1..))
            || name.is_empty()
            || name.chars().count() > 60
            || name.chars().any(char::is_control)
            || users.len() > 500
            || users.iter().any(|&u| u < 1)
        {
            return Err(DomainError::invalid("app_group_invalid", "invalid access group"));
        }
        Ok(Self {
            id,
            revision,
            name: name.into(),
            members: users.iter().copied().collect(),
            apps: GrantedApps::parse(apps.iter().map(String::as_str))?,
        })
    }
}

/// Persistence for an administrator's group editor.
#[async_trait]
pub trait GroupStore: Send + Sync {
    async fn list(&self) -> Result<Vec<AccessGroup>, DomainError>;
    async fn save(&self, group: AccessGroup) -> Result<AccessGroup, DomainError>;
    async fn remove(&self, id: i64, revision: i64) -> Result<(), DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grants_are_explicit_and_deduplicated() {
        let g = AccessGroup::parse(None, 0, "  Family ", &[2, 2], &["memos".into()]).unwrap();
        assert_eq!(g.name, "Family");
        assert_eq!(g.members.len(), 1);
        for name in [" ", "hi\nthere", &"a".repeat(61)] {
            assert!(AccessGroup::parse(None, 0, name, &[], &[]).is_err());
        }
        assert!(AccessGroup::parse(Some(1), 0, "A", &[], &[]).is_err());
        assert!(AccessGroup::parse(None, 0, "A", &[0], &[]).is_err());
    }
}
