use std::fmt;

use crate::DomainError;

/// An IANA time zone name such as `America/Sao_Paulo` or `UTC`.
///
/// Only the shape is checked here (safe to use as a path under the zoneinfo
/// folder); whether the zone exists is the `SystemTimezone` port's call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timezone(String);

impl Timezone {
    pub const MAX_LEN: usize = 64;

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let invalid = || DomainError::Invalid(format!("{raw:?} is not a valid time zone name"));
        if raw.is_empty() || raw.len() > Self::MAX_LEN {
            return Err(invalid());
        }
        let segment_ok = |s: &str| {
            !s.is_empty()
                && !s.starts_with('.')
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '-'))
        };
        if !raw.split('/').all(segment_ok) {
            return Err(invalid());
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn utc() -> Self {
        Self("UTC".to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for Timezone {
    fn default() -> Self {
        Self::utc()
    }
}

impl fmt::Display for Timezone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_iana_shapes() {
        for ok in [
            "UTC",
            "America/Sao_Paulo",
            "America/Argentina/Buenos_Aires",
            "Etc/GMT+3",
            "Etc/GMT-14",
            "America/Port-au-Prince",
        ] {
            assert_eq!(Timezone::parse(ok).unwrap().as_str(), ok);
        }
    }

    #[test]
    fn refuses_paths_that_could_escape() {
        for bad in [
            "",
            "/etc/passwd",
            "America/",
            "America//Sao_Paulo",
            "../shadow",
            "America/../../etc",
            "..",
            ".hidden",
            "America/Sao Paulo",
            "America\\Sao_Paulo",
            "UTC\0",
            "Ámérica/X",
        ] {
            assert!(Timezone::parse(bad).is_err(), "{bad:?}");
        }
        assert!(Timezone::parse(&"A".repeat(65)).is_err());
        assert!(Timezone::parse(&"A".repeat(64)).is_ok());
    }
}
