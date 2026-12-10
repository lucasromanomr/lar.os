use std::time::Duration;

use crate::DomainError;
use crate::auth::Password;
use crate::files::RelativePath;

/// Longest a link may live: one year.
pub const MAX_EXPIRY: Duration = Duration::from_secs(365 * 24 * 60 * 60);
/// Highest download limit accepted.
pub const MAX_DOWNLOADS: u32 = 1_000_000;

/// What the owner asks for, as it arrives from the client.
#[derive(Clone)]
pub struct ShareLinkInput {
    pub path: String,
    pub expires_in_seconds: Option<u64>,
    pub password: Option<String>,
    pub max_downloads: Option<u32>,
}

impl std::fmt::Debug for ShareLinkInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShareLinkInput")
            .field("path", &self.path)
            .field("expires_in_seconds", &self.expires_in_seconds)
            .field("max_downloads", &self.max_downloads)
            .finish_non_exhaustive()
    }
}

/// A validated request for a new link.
#[derive(Debug, Clone)]
pub struct NewShareLink {
    pub path: RelativePath,
    pub expires_in: Option<Duration>,
    pub password: Option<Password>,
    pub max_downloads: Option<u32>,
}

impl NewShareLink {
    /// Checks every rule: a non-root path, an expiry within a year, a limit of
    /// 1..=[`MAX_DOWNLOADS`] and a password that meets the account rules.
    pub fn parse(input: ShareLinkInput) -> Result<Self, DomainError> {
        let path = RelativePath::parse(&input.path)?;
        if path.is_root() {
            return Err(DomainError::Invalid(
                "the whole files root cannot be shared".into(),
            ));
        }
        let expires_in = input.expires_in_seconds.map(Duration::from_secs);
        if expires_in.is_some_and(|d| d.is_zero() || d > MAX_EXPIRY) {
            return Err(DomainError::Invalid(
                "a link can expire in at most one year".into(),
            ));
        }
        if input.max_downloads.is_some_and(|m| m == 0 || m > MAX_DOWNLOADS) {
            return Err(DomainError::Invalid(format!(
                "the download limit must be between 1 and {MAX_DOWNLOADS}"
            )));
        }
        let password = input.password.as_deref().map(Password::parse).transpose()?;
        Ok(Self {
            path,
            expires_in,
            password,
            max_downloads: input.max_downloads,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(path: &str) -> ShareLinkInput {
        ShareLinkInput {
            path: path.into(),
            expires_in_seconds: None,
            password: None,
            max_downloads: None,
        }
    }

    #[test]
    fn accepts_a_plain_link() {
        let link = NewShareLink::parse(input("Photos/a.jpg")).unwrap();
        assert_eq!(link.path.as_str(), "Photos/a.jpg");
        assert!(link.password.is_none());
    }

    #[test]
    fn refuses_root_and_hostile_paths() {
        for path in ["", "/", "../etc", "/etc/passwd", "a/../b"] {
            assert!(NewShareLink::parse(input(path)).is_err(), "{path:?}");
        }
    }

    #[test]
    fn expiry_between_one_second_and_one_year() {
        let with = |s| ShareLinkInput {
            expires_in_seconds: Some(s),
            ..input("a")
        };
        assert!(NewShareLink::parse(with(0)).is_err());
        assert!(NewShareLink::parse(with(MAX_EXPIRY.as_secs() + 1)).is_err());
        assert!(NewShareLink::parse(with(1)).is_ok());
        assert!(NewShareLink::parse(with(MAX_EXPIRY.as_secs())).is_ok());
    }

    #[test]
    fn download_limit_and_password_rules() {
        let max = |m| ShareLinkInput {
            max_downloads: Some(m),
            ..input("a")
        };
        assert!(NewShareLink::parse(max(0)).is_err());
        assert!(NewShareLink::parse(max(MAX_DOWNLOADS + 1)).is_err());
        assert!(NewShareLink::parse(max(1)).is_ok());
        let pw = |p: &str| ShareLinkInput {
            password: Some(p.into()),
            ..input("a")
        };
        assert!(NewShareLink::parse(pw("short")).is_err());
        assert!(NewShareLink::parse(pw("long enough")).is_ok());
    }

    #[test]
    fn debug_hides_the_password() {
        let raw = ShareLinkInput {
            password: Some("hunter2hunter2".into()),
            ..input("a")
        };
        assert!(!format!("{raw:?}").contains("hunter2"));
        assert!(!format!("{:?}", NewShareLink::parse(raw).unwrap()).contains("hunter2"));
    }
}
