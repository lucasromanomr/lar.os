use std::collections::BTreeSet;

use crate::DomainError;
use crate::apps::AppId;

/// The most apps one member can be granted; far above any real server.
pub const MAX_GRANTS: usize = 500;

/// The apps a member may use, without duplicates, in id order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GrantedApps(BTreeSet<AppId>);

impl GrantedApps {
    /// Checks every id has the shape of an app id ([`AppId::parse`]).
    pub fn parse<'a>(ids: impl IntoIterator<Item = &'a str>) -> Result<Self, DomainError> {
        let ids = ids
            .into_iter()
            .map(AppId::parse)
            .collect::<Result<BTreeSet<_>, _>>()?;
        if ids.len() > MAX_GRANTS {
            return Err(DomainError::Invalid(format!("at most {MAX_GRANTS} apps")));
        }
        Ok(Self(ids))
    }

    /// Merge existing grants without applying a single editor's size cap to the union.
    pub fn extend(&mut self, grants: Self) {
        self.0.extend(grants.0);
    }

    /// Whether the app `id` is granted.
    pub fn allows(&self, id: &str) -> bool {
        self.0.iter().any(|a| a.as_str() == id)
    }

    /// The granted ids, in order.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(AppId::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_valid_ids_once_and_refuses_others() {
        let apps = GrantedApps::parse(["jellyfin", "immich", "jellyfin"]).unwrap();
        assert_eq!(apps.iter().collect::<Vec<_>>(), ["immich", "jellyfin"]);
        assert!(apps.allows("immich"));
        assert!(!apps.allows("plex"));
        assert!(GrantedApps::parse(["../x"]).is_err());
        assert!(GrantedApps::parse([""]).is_err());
    }
}
