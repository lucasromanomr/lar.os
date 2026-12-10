//! The GitHub repository updates come from (`LAR_UPDATE_REPO`).

use std::fmt;

use crate::DomainError;

/// `owner/name`, each part made of letters, digits, `.`, `_` or `-`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateRepo(String);

impl UpdateRepo {
    /// `None` for an empty value, which turns updates off.
    pub fn parse(raw: &str) -> Result<Option<Self>, DomainError> {
        let raw = raw.trim();
        if raw.is_empty() {
            return Ok(None);
        }
        let part_ok = |p: &str| {
            !p.is_empty()
                && p.len() <= 100
                && p != "."
                && p != ".."
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        };
        match raw.split_once('/') {
            Some((owner, name)) if part_ok(owner) && part_ok(name) => Ok(Some(Self(raw.to_owned()))),
            _ => Err(DomainError::Invalid(format!(
                "{raw:?} is not a GitHub repository like owner/name"
            ))),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for UpdateRepo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_turns_updates_off() {
        assert_eq!(UpdateRepo::parse("  ").ok(), Some(None));
        let repo = UpdateRepo::parse("lucasromanomr/lar.os").ok().flatten();
        assert_eq!(
            repo.map(|r| r.to_string()).as_deref(),
            Some("lucasromanomr/lar.os")
        );
    }

    #[test]
    fn refuses_anything_that_could_change_the_url() {
        for bad in [
            "owner", "/name", "owner/", "a/b/c", "../x", "a/..", "a b/c", "a/c?x=1", "a/c#x",
        ] {
            assert!(UpdateRepo::parse(bad).is_err(), "{bad}");
        }
    }
}
