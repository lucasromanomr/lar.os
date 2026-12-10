use std::path::PathBuf;

use super::{CloudProvider, OAuthClient};
use crate::DomainError;
use crate::remote_mounts::MountName;

/// Database id of a cloud drive. Never reused, because the rclone config
/// file and the cache folder are named after it.
pub type CloudDriveId = i64;

/// What the user chooses for a cloud drive, validated.
///
/// The folder name follows the same rules as a network share
/// ([`MountName`]): one path component, so it can never point outside
/// `Volumes/`. It never reaches the rclone config or the command line as
/// anything but the final path component of the mount folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudDriveSpec {
    /// Folder name under `Volumes/`.
    pub name: MountName,
    pub provider: CloudProvider,
    /// The user's own OAuth client, used to sign in and to refresh the token.
    /// Required for providers that have no usable shared client (Google Drive).
    pub client: Option<OAuthClient>,
    /// Mount with `--read-only`.
    pub read_only: bool,
    /// Mount when the Lar starts.
    pub auto_mount: bool,
}

/// A partial change: `None` keeps the current value. The provider never
/// changes; the OAuth client changes only together with a new sign-in.
#[derive(Debug, Clone, Default)]
pub struct CloudDrivePatch {
    pub name: Option<String>,
    pub client: Option<OAuthClient>,
    pub read_only: Option<bool>,
    pub auto_mount: Option<bool>,
}

impl CloudDriveSpec {
    /// Validates the fields of a new drive. `Invalid` when the provider needs
    /// the user's own OAuth client and none is given.
    pub fn parse(
        name: &str,
        provider: CloudProvider,
        client: Option<OAuthClient>,
        read_only: bool,
        auto_mount: bool,
    ) -> Result<Self, DomainError> {
        if provider.requires_own_client() && client.is_none() {
            return Err(DomainError::Invalid(
                "Google Drive needs your own OAuth client: a client id and client secret".into(),
            ));
        }
        Ok(Self {
            name: MountName::parse(name)?,
            provider,
            client,
            read_only,
            auto_mount,
        })
    }

    /// The spec with `patch` applied and validated again.
    pub fn patched(&self, patch: CloudDrivePatch) -> Result<Self, DomainError> {
        Ok(Self {
            name: match patch.name {
                Some(n) => MountName::parse(&n)?,
                None => self.name.clone(),
            },
            provider: self.provider,
            client: patch.client.or_else(|| self.client.clone()),
            read_only: patch.read_only.unwrap_or(self.read_only),
            auto_mount: patch.auto_mount.unwrap_or(self.auto_mount),
        })
    }

    /// Whether going from `self` to `next` needs a mounted drive to be
    /// mounted again (anything but `auto_mount` changed).
    pub fn needs_remount(&self, next: &Self) -> bool {
        self.name != next.name || self.read_only != next.read_only
    }
}

/// A saved cloud drive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudDrive {
    pub id: CloudDriveId,
    pub spec: CloudDriveSpec,
    /// Where the Lar last mounted it. May be stale after a reboot; the live
    /// mount table decides whether it is really mounted.
    pub mount_point: Option<PathBuf>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client() -> Option<OAuthClient> {
        Some(OAuthClient::parse("id", "secret").unwrap())
    }

    fn spec() -> CloudDriveSpec {
        CloudDriveSpec::parse(" My Drive ", CloudProvider::GoogleDrive, client(), false, true).unwrap()
    }

    #[test]
    fn validates_the_folder_name() {
        assert_eq!(spec().name.as_str(), "My Drive");
        for bad in ["", "../x", "a/b", ".hidden"] {
            assert!(CloudDriveSpec::parse(bad, CloudProvider::GoogleDrive, client(), false, true).is_err());
        }
        // Google Drive needs the user's own client.
        assert!(CloudDriveSpec::parse("Drive", CloudProvider::GoogleDrive, None, false, true).is_err());
    }

    #[test]
    fn patch_keeps_missing_fields_and_flags_remounts() {
        let s = spec();
        let only_auto = s
            .patched(CloudDrivePatch {
                auto_mount: Some(false),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(only_auto.name, s.name);
        assert!(!only_auto.auto_mount);
        assert!(!s.needs_remount(&only_auto));
        let renamed = s
            .patched(CloudDrivePatch {
                name: Some("Drive".into()),
                ..Default::default()
            })
            .unwrap();
        assert!(s.needs_remount(&renamed));
        assert!(
            s.patched(CloudDrivePatch {
                name: Some("a/b".into()),
                ..Default::default()
            })
            .is_err()
        );
    }
}
