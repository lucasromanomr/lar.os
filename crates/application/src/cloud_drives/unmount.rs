use lar_domain::DomainError;
use lar_domain::cloud_drives::CloudDriveId;

use super::{CloudDriveDeps, CloudDriveView};

/// Use case: unmount a drive, keeping its account connected.
#[derive(Debug, Clone)]
pub struct UnmountCloudDrive {
    deps: CloudDriveDeps,
}

impl UnmountCloudDrive {
    pub fn new(deps: CloudDriveDeps) -> Self {
        Self { deps }
    }

    /// `Conflict` when not mounted, or busy and not `force`d.
    pub async fn execute(&self, id: CloudDriveId, force: bool) -> Result<CloudDriveView, DomainError> {
        let _guard = self.deps.acquire().await;
        let drive = self.deps.repo.get(id).await?;
        self.deps.unmount_now(drive, force).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::cloud_drives::CloudDriveStatus;

    use super::super::fakes::Fixture;
    use super::*;

    #[tokio::test]
    async fn unmounts_and_forgets_the_folder() {
        let fx = Fixture::new();
        let d = fx.connected("Drive", Some("/DATA/Volumes/Drive"));
        fx.mounter.set_running(d.id, "/DATA/Volumes/Drive");
        let view = UnmountCloudDrive::new(fx.deps())
            .execute(d.id, false)
            .await
            .unwrap();
        assert_eq!(view.status, CloudDriveStatus::Connected);
        assert_eq!(fx.repo.all()[0].mount_point, None);
    }

    #[tokio::test]
    async fn not_mounted_and_busy_are_conflicts() {
        let fx = Fixture::new();
        let d = fx.connected("Drive", Some("/DATA/Volumes/Drive"));
        let uc = UnmountCloudDrive::new(fx.deps());
        assert!(matches!(
            uc.execute(d.id, false).await,
            Err(DomainError::Conflict(_))
        ));
        fx.mounter.set_running(d.id, "/DATA/Volumes/Drive");
        fx.mounter.set_busy(true);
        assert!(matches!(
            uc.execute(d.id, false).await,
            Err(DomainError::Conflict(_))
        ));
        assert!(uc.execute(d.id, true).await.is_ok());
    }
}
