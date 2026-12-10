use super::{Host, MountName, NfsVersion, Secret, ShareKind, SharePath, SmbUsername, SmbVersion};
use crate::DomainError;

/// SMB sign-in. Without one the share is mounted as `guest`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmbLogin {
    pub username: SmbUsername,
    pub password: Secret,
}

/// Protocol-specific settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Protocol {
    Smb {
        login: Option<SmbLogin>,
        /// `None` lets the kernel and server agree on a dialect.
        version: Option<SmbVersion>,
    },
    Nfs {
        /// `None` lets `mount.nfs` negotiate.
        version: Option<NfsVersion>,
    },
}

impl Protocol {
    /// SMB or NFS.
    pub fn kind(&self) -> ShareKind {
        match self {
            Self::Smb { .. } => ShareKind::Smb,
            Self::Nfs { .. } => ShareKind::Nfs,
        }
    }
}

/// Everything the user configures for one remote mount, validated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteMountSpec {
    /// Folder name under `Volumes/`.
    pub name: MountName,
    pub host: Host,
    pub share: SharePath,
    pub protocol: Protocol,
    /// Mount with `ro`.
    pub read_only: bool,
    /// Mount when the LarOS starts.
    pub auto_mount: bool,
}

/// Unvalidated fields of a new remote mount, as they come from a request.
#[derive(Debug, Clone)]
pub struct RemoteMountInput {
    pub name: String,
    pub kind: ShareKind,
    pub host: String,
    pub share: String,
    /// SMB only. `None` or blank: guest access.
    pub username: Option<String>,
    /// SMB only, and only with a username.
    pub password: Option<Secret>,
    /// Protocol version; `None` or blank: negotiate.
    pub version: Option<String>,
    pub read_only: bool,
    pub auto_mount: bool,
}

/// A partial change. `None` keeps the current value. A blank `username`
/// switches to guest access (and drops the password); a blank `version`
/// goes back to negotiating. The kind never changes.
#[derive(Debug, Clone, Default)]
pub struct RemoteMountPatch {
    pub name: Option<String>,
    pub host: Option<String>,
    pub share: Option<String>,
    pub username: Option<String>,
    pub password: Option<Secret>,
    pub version: Option<String>,
    pub read_only: Option<bool>,
    pub auto_mount: Option<bool>,
}

fn blank_to_none(v: Option<String>) -> Option<String> {
    v.filter(|s| !s.trim().is_empty())
}

impl RemoteMountSpec {
    /// Validates every field and the rules between them.
    pub fn parse(input: RemoteMountInput) -> Result<Self, DomainError> {
        let username = blank_to_none(input.username);
        let version = blank_to_none(input.version);
        let protocol = match input.kind {
            ShareKind::Smb => {
                let login = match (username, input.password) {
                    (Some(u), password) => Some(SmbLogin {
                        username: SmbUsername::parse(&u)?,
                        password: password.unwrap_or(Secret::parse("")?),
                    }),
                    (None, Some(_)) => {
                        return Err(DomainError::Invalid("a password needs a username".into()));
                    }
                    (None, None) => None,
                };
                Protocol::Smb {
                    login,
                    version: version
                        .as_deref()
                        .map(|v| SmbVersion::parse(v.trim()))
                        .transpose()?,
                }
            }
            ShareKind::Nfs => {
                if username.is_some() || input.password.is_some() {
                    return Err(DomainError::Invalid(
                        "NFS shares take no username or password".into(),
                    ));
                }
                Protocol::Nfs {
                    version: version
                        .as_deref()
                        .map(|v| NfsVersion::parse(v.trim()))
                        .transpose()?,
                }
            }
        };
        Ok(Self {
            name: MountName::parse(&input.name)?,
            host: Host::parse(&input.host)?,
            share: SharePath::parse(input.kind, &input.share)?,
            protocol,
            read_only: input.read_only,
            auto_mount: input.auto_mount,
        })
    }

    /// SMB or NFS.
    pub fn kind(&self) -> ShareKind {
        self.protocol.kind()
    }

    /// Back to raw fields, so a patch can be applied and validated as a whole.
    fn to_input(&self) -> RemoteMountInput {
        let (username, password, version) = match &self.protocol {
            Protocol::Smb { login, version } => (
                login.as_ref().map(|l| l.username.as_str().to_owned()),
                login.as_ref().map(|l| l.password.clone()),
                version.map(|v| v.as_str().to_owned()),
            ),
            Protocol::Nfs { version } => (None, None, version.map(|v| v.as_str().to_owned())),
        };
        RemoteMountInput {
            name: self.name.as_str().to_owned(),
            kind: self.kind(),
            host: self.host.as_str().to_owned(),
            share: self.share.as_str().to_owned(),
            username,
            password,
            version,
            read_only: self.read_only,
            auto_mount: self.auto_mount,
        }
    }

    /// This spec with `patch` applied, validated again as a whole.
    pub fn patched(&self, patch: RemoteMountPatch) -> Result<Self, DomainError> {
        let mut input = self.to_input();
        if let Some(name) = patch.name {
            input.name = name;
        }
        if let Some(host) = patch.host {
            input.host = host;
        }
        if let Some(share) = patch.share {
            input.share = share;
        }
        if let Some(username) = patch.username {
            if username.trim().is_empty() {
                input.password = None;
            }
            input.username = Some(username);
        }
        if let Some(password) = patch.password {
            input.password = Some(password);
        }
        if let Some(version) = patch.version {
            input.version = Some(version);
        }
        if let Some(read_only) = patch.read_only {
            input.read_only = read_only;
        }
        if let Some(auto_mount) = patch.auto_mount {
            input.auto_mount = auto_mount;
        }
        Self::parse(input)
    }

    /// Whether going from `self` to `next` changes what is mounted, so a
    /// mounted share has to be unmounted and mounted again. Only `auto_mount`
    /// can change without that.
    pub fn needs_remount(&self, next: &Self) -> bool {
        Self {
            auto_mount: next.auto_mount,
            ..self.clone()
        } != *next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn smb_input() -> RemoteMountInput {
        RemoteMountInput {
            name: "NAS".into(),
            kind: ShareKind::Smb,
            host: "nas.local".into(),
            share: "Photos".into(),
            username: Some("lucas".into()),
            password: Some(Secret::parse("pw").unwrap()),
            version: Some("3.0".into()),
            read_only: false,
            auto_mount: true,
        }
    }

    #[test]
    fn parses_smb_with_login() {
        let spec = RemoteMountSpec::parse(smb_input()).unwrap();
        let Protocol::Smb {
            login: Some(login),
            version,
        } = &spec.protocol
        else {
            panic!("expected an SMB login");
        };
        assert_eq!(login.username.as_str(), "lucas");
        assert_eq!(login.password.expose(), "pw");
        assert_eq!(*version, Some(SmbVersion::V3_0));
    }

    #[test]
    fn blank_username_means_guest_and_password_alone_is_refused() {
        let guest = RemoteMountSpec::parse(RemoteMountInput {
            username: Some(" ".into()),
            password: None,
            version: Some(String::new()),
            ..smb_input()
        })
        .unwrap();
        assert_eq!(
            guest.protocol,
            Protocol::Smb {
                login: None,
                version: None
            }
        );
        assert!(
            RemoteMountSpec::parse(RemoteMountInput {
                username: None,
                ..smb_input()
            })
            .is_err()
        );
    }

    #[test]
    fn nfs_takes_no_login_and_its_own_versions() {
        let nfs = RemoteMountInput {
            kind: ShareKind::Nfs,
            share: "/srv/photos".into(),
            username: None,
            password: None,
            version: Some("4.2".into()),
            ..smb_input()
        };
        assert!(RemoteMountSpec::parse(nfs.clone()).is_ok());
        assert!(
            RemoteMountSpec::parse(RemoteMountInput {
                username: Some("lucas".into()),
                ..nfs.clone()
            })
            .is_err()
        );
        assert!(
            RemoteMountSpec::parse(RemoteMountInput {
                version: Some("3.1.1".into()),
                ..nfs
            })
            .is_err()
        );
    }

    #[test]
    fn patch_keeps_unset_fields_and_revalidates() {
        let spec = RemoteMountSpec::parse(smb_input()).unwrap();
        let renamed = spec
            .patched(RemoteMountPatch {
                name: Some("Backup".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(renamed.name.as_str(), "Backup");
        assert_eq!(renamed.protocol, spec.protocol);
        assert!(
            spec.patched(RemoteMountPatch {
                host: Some("bad host".into()),
                ..Default::default()
            })
            .is_err()
        );
        let guest = spec
            .patched(RemoteMountPatch {
                username: Some(String::new()),
                ..Default::default()
            })
            .unwrap();
        assert!(matches!(guest.protocol, Protocol::Smb { login: None, .. }));
    }

    #[test]
    fn only_auto_mount_changes_without_a_remount() {
        let spec = RemoteMountSpec::parse(smb_input()).unwrap();
        let auto = RemoteMountSpec {
            auto_mount: false,
            ..spec.clone()
        };
        assert!(!spec.needs_remount(&auto));
        let ro = RemoteMountSpec {
            read_only: true,
            ..spec.clone()
        };
        assert!(spec.needs_remount(&ro));
        let new_password = spec
            .patched(RemoteMountPatch {
                password: Some(Secret::parse("other").unwrap()),
                ..Default::default()
            })
            .unwrap();
        assert!(spec.needs_remount(&new_password));
    }
}
