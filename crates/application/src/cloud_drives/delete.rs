use lar_domain::DomainError;
use lar_domain::cloud_drives::{CloudDriveId, CloudDriveStatus};

use super::CloudDriveDeps;

/// Use case: unmount a drive and forget it, token included.
#[derive(Debug, Clone)]
pub struct DeleteCloudDrive {
    deps: CloudDriveDeps,
}

impl DeleteCloudDrive {
    pub fn new(deps: CloudDriveDeps) -> Self {
        Self { deps }
    }

    /// Unmounts first (busy answers `Conflict` unless `force`), detaches a
    /// dead mount if one is left, cancels its sign-in, deletes the rclone
    /// config (the token) and the cache, then the entry. The access stays
    /// listed in the Google account until the user removes it there.
    pub async fn execute(&self, id: CloudDriveId, force: bool) -> Result<(), DomainError> {
        let _guard = self.deps.acquire().await;
        let drive = self.deps.repo.get(id).await?;
        let view = self.deps.view(drive).await?;
        let drive = match view.status {
            CloudDriveStatus::Mounted(_) | CloudDriveStatus::Mounting => {
                self.deps.unmount_now(view.drive, force).await?.drive
            }
            _ => {
                self.deps.clean_stale(&view.drive).await;
                view.drive
            }
        };
        self.deps.sign_ins.cancel(id);
        self.deps.configs.remove(drive.id).await?;
        self.deps.repo.delete(drive.id).await?;
        self.deps.forget(drive.id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::StartSignIn;
    use super::super::fakes::Fixture;
    use super::*;

    #[tokio::test]
    async fn unmounts_cancels_and_forgets() {
        let fx = Fixture::new();
        let d = fx.connected("Drive", Some("/DATA/Volumes/Drive"));
        fx.mounter.set_running(d.id, "/DATA/Volumes/Drive");
        StartSignIn::new(fx.deps()).execute(d.id, None).await.unwrap();
        DeleteCloudDrive::new(fx.deps())
            .execute(d.id, false)
            .await
            .unwrap();
        assert!(fx.repo.all().is_empty());
        assert_eq!(fx.configs.text(d.id), None);
        assert_eq!(fx.dropped(), 1);
        assert_eq!(fx.mounter.calls(), ["unmount /DATA/Volumes/Drive force=false"]);
    }

    #[tokio::test]
    async fn busy_without_force_keeps_everything() {
        let fx = Fixture::new();
        let d = fx.connected("Drive", Some("/DATA/Volumes/Drive"));
        fx.mounter.set_running(d.id, "/DATA/Volumes/Drive");
        fx.mounter.set_busy(true);
        let uc = DeleteCloudDrive::new(fx.deps());
        assert!(matches!(
            uc.execute(d.id, false).await,
            Err(DomainError::Conflict(_))
        ));
        assert!(fx.configs.text(d.id).is_some());
        uc.execute(d.id, true).await.unwrap();
        assert!(fx.repo.all().is_empty());
    }

    #[tokio::test]
    async fn detaches_a_dead_mount() {
        let fx = Fixture::new();
        let d = fx.connected("Drive", Some("/DATA/Volumes/Drive"));
        fx.mounter.set_stale("/DATA/Volumes/Drive");
        DeleteCloudDrive::new(fx.deps())
            .execute(d.id, false)
            .await
            .unwrap();
        assert_eq!(fx.mounter.calls(), ["unmount /DATA/Volumes/Drive force=true"]);
    }
}
