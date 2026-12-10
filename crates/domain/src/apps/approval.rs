//! The user's consent to what an app may do on the server. An app that asks
//! for host-level power (see [`Permissions::is_elevated`]) is installed or
//! updated only with the user's explicit approval of those exact permissions;
//! the approval holds for one exact compose file, known by its digest.

use std::fmt::Write as _;

use sha2::{Digest, Sha256};

use super::Permissions;
use crate::DomainError;

/// Fingerprint of a compose file as LarOS writes it: the SHA-256 of its text,
/// in lowercase hex.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposeDigest(String);

impl ComposeDigest {
    /// The digest of `yaml`, byte for byte.
    pub fn of(yaml: &str) -> Self {
        let hash = Sha256::digest(yaml.as_bytes());
        let mut hex = String::with_capacity(64);
        for byte in hash.iter() {
            // Writing to a `String` cannot fail.
            let _ = write!(hex, "{byte:02x}");
        }
        Self(hex)
    }

    /// Reads a stored digest; `None` unless it is 64 lowercase hex digits.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let hex = text.len() == 64
            && text
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        hex.then(|| Self(text.to_owned()))
    }

    /// The hex text, as stored.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What the user already accepted for an installed app: the file it runs
/// and the permissions that file asks for.
#[derive(Debug, Clone, Copy)]
pub struct Accepted<'a> {
    pub digest: &'a ComposeDigest,
    pub permissions: &'a Permissions,
}

/// Whether installing the file with `digest`, which asks for `asked`, needs
/// the user's explicit consent. A fresh install (`accepted` is `None`) needs
/// it when the app is elevated. A change to an installed app needs it unless
/// the file is the one already accepted, or it is not elevated and asks for
/// nothing beyond what was accepted.
pub fn needs_consent(asked: &Permissions, digest: &ComposeDigest, accepted: Option<Accepted<'_>>) -> bool {
    match accepted {
        Some(a) if a.digest == digest => false,
        Some(a) => asked.is_elevated() || !asked.within(a.permissions),
        None => asked.is_elevated(),
    }
}

/// Fails with the `app_permissions_unapproved` conflict when consent is
/// `needed` (see [`needs_consent`]) and `approved`, the permissions the user
/// saw and allowed, does not cover everything the file asks for.
pub fn require_consent(
    needed: bool,
    asked: &Permissions,
    approved: Option<&Permissions>,
) -> Result<(), DomainError> {
    if !needed || approved.is_some_and(|a| asked.within(a)) {
        return Ok(());
    }
    Err(DomainError::conflict(
        "app_permissions_unapproved",
        "the app asks for permissions the user has not approved",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn privileged() -> Permissions {
        Permissions {
            privileged: true,
            ..Permissions::default()
        }
    }

    #[test]
    fn digests_are_stable_hex() {
        let d = ComposeDigest::of("services: {}\n");
        assert_eq!(d.as_str().len(), 64);
        assert_eq!(d, ComposeDigest::of("services: {}\n"));
        assert_ne!(d, ComposeDigest::of("services: {}"));
        assert_eq!(ComposeDigest::parse(&format!("{}\n", d.as_str())), Some(d));
        assert_eq!(ComposeDigest::parse("abc"), None);
        assert_eq!(ComposeDigest::parse(&"G".repeat(64)), None);
    }

    #[test]
    fn fresh_installs_need_consent_only_when_elevated() {
        let d = ComposeDigest::of("a");
        assert!(!needs_consent(&Permissions::default(), &d, None));
        let shared = Permissions {
            shared_folders: vec!["/DATA/Media".into()],
            ..Permissions::default()
        };
        assert!(!needs_consent(&shared, &d, None));
        assert!(needs_consent(&privileged(), &d, None));
    }

    #[test]
    fn changes_need_consent_unless_the_exact_file_or_nothing_new() {
        let (old, new) = (ComposeDigest::of("a"), ComposeDigest::of("b"));
        let p = privileged();
        let same = Accepted {
            digest: &old,
            permissions: &p,
        };
        assert!(!needs_consent(&p, &old, Some(same)), "the accepted file");
        assert!(needs_consent(&p, &new, Some(same)), "a new elevated file");
        let plain = Permissions::default();
        let accepted_plain = Accepted {
            digest: &old,
            permissions: &plain,
        };
        assert!(!needs_consent(&plain, &new, Some(accepted_plain)));
        let more = Permissions {
            shared_folders: vec!["/DATA/Photos".into()],
            ..Permissions::default()
        };
        assert!(needs_consent(&more, &new, Some(accepted_plain)), "a new folder");
    }

    #[test]
    fn approval_must_cover_what_is_asked() {
        let asked = Permissions {
            capabilities: vec!["SYS_ADMIN".into()],
            ..privileged()
        };
        let err = require_consent(true, &asked, None).unwrap_err();
        assert_eq!(err.code(), Some("app_permissions_unapproved"));
        assert!(require_consent(true, &asked, Some(&privileged())).is_err());
        assert!(require_consent(true, &asked, Some(&asked)).is_ok());
        assert!(require_consent(false, &asked, None).is_ok());
    }
}
