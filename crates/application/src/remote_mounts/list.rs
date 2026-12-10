use super::{RemoteMountDeps, RemoteMountView};
use lar_domain::DomainError;

/// Every saved mount with its status, and which mount helpers are installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteMountListing {
    /// `mount.cifs` (package `cifs-utils`) is installed.
    pub smb_helper: bool,
    /// `mount.nfs` (package `nfs-common`) is installed.
    pub nfs_helper: bool,
    pub mounts: Vec<RemoteMountView>,
}

/// Use case: list the saved remote mounts.
#[derive(Debug, Clone)]
pub struct ListRemoteMounts {
    deps: RemoteMountDeps,
}

impl ListRemoteMounts {
    pub fn new(deps: RemoteMountDeps) -> Self {
        Self { deps }
    }

    /// Reads the saved entries and the live mount table. Takes no lock, so a
    /// mount in progress shows as not mounted yet.
    pub async fn execute(&self) -> Result<RemoteMountListing, DomainError> {
        let (smb_helper, nfs_helper) = self.deps.helpers().await;
        let mounts = self.deps.views(self.deps.repo.list().await?).await?;
        Ok(RemoteMountListing {
            smb_helper,
            nfs_helper,
            mounts,
        })
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::remote_mounts::{MountStatus, ShareKind};

    use super::super::fakes::{Fixture, nfs_spec, smb_spec};
    use super::*;

    #[tokio::test]
    async fn lists_with_live_status_and_helpers() {
        let fx = Fixture::new();
        fx.mounter.set_helper(ShareKind::Nfs, false);
        let smb = fx.repo.seed(smb_spec("NAS"), Some("/DATA/Volumes/NAS"));
        fx.repo.seed(nfs_spec("Backup"), None);
        fx.mounter.set_live(ShareKind::Smb, "/DATA/Volumes/NAS");
        let listing = ListRemoteMounts::new(fx.deps()).execute().await.unwrap();
        assert!(listing.smb_helper && !listing.nfs_helper);
        assert_eq!(listing.mounts.len(), 2);
        assert_eq!(listing.mounts[0].mount.id, smb.id);
        assert_eq!(
            listing.mounts[0].status,
            MountStatus::Mounted("/DATA/Volumes/NAS".into())
        );
        assert_eq!(
            listing.mounts[1].status,
            MountStatus::HelperMissing(ShareKind::Nfs)
        );
    }
}
