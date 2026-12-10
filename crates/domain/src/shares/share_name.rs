use std::fmt;

use crate::DomainError;

/// Section names Samba gives a meaning of its own; a share may not take them.
const RESERVED: [&str; 4] = ["global", "homes", "printers", "print$"];

/// The name a share is seen under on the network (`\\lar\<name>`): 1 to 32
/// characters of `A-Z`, `a-z`, `0-9`, space, `_` or `-`, after trimming, and
/// not one of Samba's reserved section names. Names compare without case,
/// because SMB clients treat `Media` and `media` as the same share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareName(String);

impl ShareName {
    pub const MAX_CHARS: usize = 32;

    /// Trims the input, then checks the rules.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let name = raw.trim();
        if name.is_empty() || name.chars().count() > Self::MAX_CHARS {
            return Err(DomainError::Invalid(format!(
                "share name must be 1 to {} characters",
                Self::MAX_CHARS
            )));
        }
        if !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '-'))
        {
            return Err(DomainError::Invalid(
                "share name may only use letters, digits, spaces, '_' and '-'".into(),
            ));
        }
        if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(name)) {
            return Err(DomainError::Invalid(format!("{name} is a reserved share name")));
        }
        Ok(Self(name.to_owned()))
    }

    /// `Time Machine`, the default name of the backup destination.
    pub fn time_machine() -> Self {
        Self("Time Machine".to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// True when both names reach the same share (case-insensitive).
    pub fn same_as(&self, other: &ShareName) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }

    /// `Conflict` when another share (or the Time Machine destination) in
    /// `taken` already answers to this name.
    pub fn ensure_free<'a>(&self, taken: impl IntoIterator<Item = &'a ShareName>) -> Result<(), DomainError> {
        if taken.into_iter().any(|t| self.same_as(t)) {
            return Err(DomainError::Conflict(format!(
                "a share named {self} already exists"
            )));
        }
        Ok(())
    }
}

impl fmt::Display for ShareName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_and_accepts_the_allowed_characters() {
        assert_eq!(
            ShareName::parse("  My Media_1-a ").unwrap().as_str(),
            "My Media_1-a"
        );
        assert!(ShareName::parse(&"a".repeat(32)).is_ok());
    }

    #[test]
    fn refuses_bad_names() {
        let long = "a".repeat(33);
        for bad in [
            "",
            "   ",
            long.as_str(),
            "a]b",
            "[x",
            "a\nb",
            "a%U",
            "ipc$",
            "a/b",
            "a\\b",
            "é",
            "a=b",
            "a;b",
        ] {
            assert!(ShareName::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn refuses_reserved_names_in_any_case() {
        for bad in ["global", "GLOBAL", "Homes", "printers"] {
            assert!(ShareName::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn compares_without_case() {
        let a = ShareName::parse("Media").unwrap();
        assert!(a.same_as(&ShareName::parse("MEDIA").unwrap()));
        assert!(!a.same_as(&ShareName::parse("Movies").unwrap()));
    }

    #[test]
    fn ensure_free_reports_a_conflict() {
        let a = ShareName::parse("Media").unwrap();
        let taken = [
            ShareName::parse("Docs").unwrap(),
            ShareName::parse("mEdIa").unwrap(),
        ];
        assert!(matches!(a.ensure_free(&taken), Err(DomainError::Conflict(_))));
        assert!(a.ensure_free(&taken[..1]).is_ok());
    }
}
