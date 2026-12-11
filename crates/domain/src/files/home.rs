//! Where a member's own files live: one folder per user under `Users/` in the files root.

use super::RelativePath;
use crate::DomainError;
use crate::auth::Username;

/// The folder below the files root that holds every member's home folder.
pub const HOMES_FOLDER: &str = "Users";

/// The home folder of `username`, relative to the files root. Usernames are already
/// safe path segments (lowercase letters, digits, `_`, `.`, `-`; never `.` or `..`).
pub fn home_folder(username: &Username) -> Result<RelativePath, DomainError> {
    RelativePath::parse(&format!("{HOMES_FOLDER}/{username}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn homes_live_under_users() {
        let name = Username::parse("ana").unwrap();
        assert_eq!(home_folder(&name).unwrap().as_str(), "Users/ana");
    }
}
