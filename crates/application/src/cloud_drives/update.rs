use lar_domain::DomainError;
use lar_domain::cloud_drives::{CloudDriveId, CloudDrivePatch};

use super::{CloudDriveDeps, CloudDriveView};

/// Use case: rename a drive or change its options.
#[derive(Debug, Clone)]
pub struct UpdateCloudDrive {
    deps: CloudDriveDeps,
}

impl UpdateCloudDrive {
    pub fn new(deps: CloudDriveDeps) -> Self {
        Self { deps }
    }

    /// A mounted drive whose name or read-only flag changes is unmounted
    /// (never forced: busy answers `Conflict` and nothing changes), saved and
    /// mounted again. When saving fails, the old settings are mounted again
    /// and the error is returned.
    pub async fn execute(
        &self,
        id: CloudDriveId,
        patch: CloudDrivePatch,
    ) -> Result<CloudDriveView, DomainError> {
        let _guard = self.deps.acquire().await;
        let drive = self.deps.repo.get(id).await?;
        let next = drive.spec.patched(patch)?;
        let current = self.deps.view(drive).await?;
        if !(current.status.is_mounted() && current.drive.spec.needs_remount(&next)) {
            let saved = self.deps.repo.update(id, &next).await?;
            return self.deps.view(saved).await;
        }
        let unmounted = self.deps.unmount_now(current.drive, false).await?.drive;
        match self.deps.repo.update(id, &next).await {
            Ok(saved) => self.deps.mount_now(saved).await,
            Err(e) => {
                let _ = self.deps.mount_now(unmounted).await;
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::Fixture;
    use super::*;

    #[tokio::test]
    async fn renaming_a_mounted_drive_moves_it() {
        let fx = Fixture::new();
        let d = fx.connected("Drive", Some("/DATA/Volumes/Drive"));
        fx.mounter.set_running(d.id, "/DATA/Volumes/Drive");
        let view = UpdateCloudDrive::new(fx.deps())
            .execute(
                d.id,
                CloudDrivePatch {
                    name: Some("Google".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(
            view.drive.mount_point.as_deref(),
            Some(std::path::Path::new("/DATA/Volumes/Google"))
        );
        assert_eq!(
            fx.mounter.calls(),
            ["unmount /DATA/Volumes/Drive force=false", "mount Google reuse="]
        );
    }

    #[tokio::test]
    async fn auto_mount_only_touches_nothing_and_clash_remounts_the_old() {
        let fx = Fixture::new();
        fx.connected("Other", None);
        let d = fx.connected("Drive", Some("/DATA/Volumes/Drive"));
        fx.mounter.set_running(d.id, "/DATA/Volumes/Drive");
        let uc = UpdateCloudDrive::new(fx.deps());
        let view = uc
            .execute(
                d.id,
                CloudDrivePatch {
                    auto_mount: Some(false),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert!(view.status.is_mounted() && !view.drive.spec.auto_mount);
        assert!(fx.mounter.calls().is_empty());
        let clash = uc
            .execute(
                d.id,
                CloudDrivePatch {
                    name: Some("Other".into()),
                    ..Default::default()
                },
            )
            .await;
        assert!(matches!(clash, Err(DomainError::Conflict(_))));
        assert_eq!(fx.mounter.calls().last().unwrap(), "mount Drive reuse=");
    }
}
