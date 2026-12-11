use std::collections::HashSet;

use crate::DomainError;
use crate::files::{HOMES_FOLDER, RelativePath};

/// The most folders one member can be given.
pub const MAX_FOLDER_GRANTS: usize = 100;

/// A folder of the files root shared with one member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderGrant {
    pub id: i64,
    pub path: RelativePath,
    /// `false`: the member can only look and download.
    pub writable: bool,
}

impl FolderGrant {
    /// The name the member sees: the folder's own.
    pub fn name(&self) -> &str {
        self.path.name().unwrap_or_default()
    }
}

/// A grant before it is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFolderGrant {
    pub path: RelativePath,
    pub writable: bool,
}

/// Refuses the files root itself (that would be everything), the members' home folders
/// (that would hand one member another's files), the same folder twice and more than
/// [`MAX_FOLDER_GRANTS`].
pub fn check_grants(grants: &[NewFolderGrant]) -> Result<(), DomainError> {
    if grants.len() > MAX_FOLDER_GRANTS {
        return Err(DomainError::Invalid(format!(
            "at most {MAX_FOLDER_GRANTS} folders"
        )));
    }
    if grants.iter().any(|g| g.path.is_root()) {
        return Err(DomainError::invalid(
            "shared_folders_root",
            "the whole files root cannot be shared with a member",
        ));
    }
    let homes = RelativePath::parse(HOMES_FOLDER)?;
    if grants.iter().any(|g| g.path.below(&homes).is_some()) {
        return Err(DomainError::invalid(
            "shared_folders_homes",
            "the members' home folders cannot be shared",
        ));
    }
    let mut seen = HashSet::new();
    if grants.iter().any(|g| !seen.insert(g.path.as_str())) {
        return Err(DomainError::Invalid("the same folder is listed twice".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grant(path: &str) -> NewFolderGrant {
        NewFolderGrant {
            path: RelativePath::parse(path).unwrap(),
            writable: false,
        }
    }

    #[test]
    fn refuses_the_root_and_repeats() {
        assert!(check_grants(&[grant("Media"), grant("Docs/Family")]).is_ok());
        assert!(check_grants(&[grant("")]).is_err());
        assert!(check_grants(&[grant("Media"), grant("Media")]).is_err());
        assert!(check_grants(&[grant("Users")]).is_err());
        assert!(check_grants(&[grant("Users/ana")]).is_err());
        assert!(check_grants(&[grant("Usersfolder")]).is_ok());
    }

    #[test]
    fn the_name_is_the_last_segment() {
        let g = FolderGrant {
            id: 1,
            path: RelativePath::parse("Docs/Family").unwrap(),
            writable: true,
        };
        assert_eq!(g.name(), "Family");
    }
}
