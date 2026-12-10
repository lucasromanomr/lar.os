use std::fmt;

use super::{ShareKind, check_plain};
use crate::DomainError;

/// What to mount on the remote host: an SMB share (`Photos`, `Photos/2024`)
/// or an NFS export path (`/srv/photos`).
///
/// SMB paths are normalised: `\` becomes `/` and leading slashes go, so
/// `\\Photos\2024` and `/Photos/2024` both read `Photos/2024`. NFS paths must
/// be absolute. Neither may hold `,`, control characters, empty, `.` or `..`
/// components, or start with `-`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharePath(String);

const MAX_CHARS: usize = 1024;

impl SharePath {
    /// Validates the share or export for `kind`.
    pub fn parse(kind: ShareKind, s: &str) -> Result<Self, DomainError> {
        let s = s.trim();
        let normalised = match kind {
            ShareKind::Smb => s.replace('\\', "/").trim_start_matches('/').to_owned(),
            ShareKind::Nfs => {
                if !s.starts_with('/') {
                    return Err(DomainError::Invalid(
                        "an NFS export must be an absolute path such as /srv/photos".into(),
                    ));
                }
                s.to_owned()
            }
        };
        // `=` is harmless in a share name (`ip=` needs a comma to become an option), so only `,` is refused.
        check_plain("share", &normalised, MAX_CHARS, false)?;
        if normalised.contains(',') {
            return Err(DomainError::Invalid("share must not contain ','".into()));
        }
        let body = normalised.trim_start_matches('/').trim_end_matches('/');
        // NFS `/` alone exports the root; anything else must be plain components.
        let root_export = kind == ShareKind::Nfs && body.is_empty();
        if !root_export && body.split('/').any(|c| c.is_empty() || c == "." || c == "..") {
            return Err(DomainError::Invalid(
                "share must not contain empty, '.' or '..' parts".into(),
            ));
        }
        let trimmed = normalised.trim_end_matches('/');
        Ok(Self(if trimmed.is_empty() {
            "/".into()
        } else {
            trimmed.to_owned()
        }))
    }

    /// The validated path.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SharePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn smb(s: &str) -> Result<String, DomainError> {
        SharePath::parse(ShareKind::Smb, s).map(|p| p.0)
    }

    fn nfs(s: &str) -> Result<String, DomainError> {
        SharePath::parse(ShareKind::Nfs, s).map(|p| p.0)
    }

    #[test]
    fn normalises_smb_shares() {
        assert_eq!(smb("Photos").unwrap(), "Photos");
        assert_eq!(smb("\\\\Photos\\2024").unwrap(), "Photos/2024");
        assert_eq!(smb("/Photos/2024/").unwrap(), "Photos/2024");
        assert_eq!(smb("My Photos").unwrap(), "My Photos");
    }

    #[test]
    fn keeps_nfs_exports_absolute() {
        assert_eq!(nfs("/srv/photos").unwrap(), "/srv/photos");
        assert_eq!(nfs("/srv/photos/").unwrap(), "/srv/photos");
        assert_eq!(nfs("/").unwrap(), "/");
        assert!(nfs("srv/photos").is_err());
    }

    #[test]
    fn rejects_injection_and_traversal() {
        for s in ["", "/", "a,ro", "a\nb", "-o", "a/../b", "a//b", "./a"] {
            assert!(smb(s).is_err(), "smb {s:?}");
        }
        for s in ["/a,ro", "/a\nb", "/a/../b", "/a//b", "-o"] {
            assert!(nfs(s).is_err(), "nfs {s:?}");
        }
    }
}
