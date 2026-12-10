use lar_domain::DomainError;

use super::{CloudDriveDeps, CloudDriveView};

/// Every saved drive with its status, and which packages are missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudDriveListing {
    /// `rclone` and/or `fuse3` when not installed.
    pub missing_packages: Vec<&'static str>,
    pub drives: Vec<CloudDriveView>,
}

/// Use case: list the saved cloud drives.
#[derive(Debug, Clone)]
pub struct ListCloudDrives {
    deps: CloudDriveDeps,
}

impl ListCloudDrives {
    pub fn new(deps: CloudDriveDeps) -> Self {
        Self { deps }
    }

    /// Takes no lock, so a mount in progress shows as "mounting" or not mounted yet.
    pub async fn execute(&self) -> Result<CloudDriveListing, DomainError> {
        let missing_packages = self.deps.missing_helpers().await;
        let drives = self.deps.views(self.deps.repo.list().await?).await?;
        Ok(CloudDriveListing {
            missing_packages,
            drives,
        })
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::cloud_drives::CloudDriveStatus;

    use super::super::fakes::{Fixture, spec};
    use super::*;

    #[tokio::test]
    async fn lists_with_live_status() {
        let fx = Fixture::new();
        let a = fx.connected("A", Some("/DATA/Volumes/A"));
        fx.mounter.set_running(a.id, "/DATA/Volumes/A");
        fx.repo.seed(spec("B"), None);
        let listing = ListCloudDrives::new(fx.deps()).execute().await.unwrap();
        assert!(listing.missing_packages.is_empty());
        assert_eq!(
            listing.drives[0].status,
            CloudDriveStatus::Mounted("/DATA/Volumes/A".into())
        );
        assert_eq!(listing.drives[1].status, CloudDriveStatus::NotConnected);
    }

    #[tokio::test]
    async fn reports_missing_packages() {
        let fx = Fixture::new();
        *fx.mounter.missing.lock().unwrap() = vec!["rclone", "fuse3"];
        fx.repo.seed(spec("A"), None);
        let listing = ListCloudDrives::new(fx.deps()).execute().await.unwrap();
        assert_eq!(listing.missing_packages, ["rclone", "fuse3"]);
        assert_eq!(
            listing.drives[0].status,
            CloudDriveStatus::HelperMissing(vec!["rclone", "fuse3"])
        );
    }
}
