use lar_domain::DomainError;
use lar_domain::cloud_drives::CloudDriveId;

use super::{CloudDriveDeps, CloudDriveView};

/// Use case: mount a connected drive now.
#[derive(Debug, Clone)]
pub struct MountCloudDrive {
    deps: CloudDriveDeps,
}

impl MountCloudDrive {
    pub fn new(deps: CloudDriveDeps) -> Self {
        Self { deps }
    }

    /// `Conflict` when already mounted, being mounted or not connected. A
    /// failed attempt comes back as the status, not as an error.
    pub async fn execute(&self, id: CloudDriveId) -> Result<CloudDriveView, DomainError> {
        let _guard = self.deps.acquire().await;
        let drive = self.deps.repo.get(id).await?;
        self.deps.mount_now(drive).await
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use lar_domain::cloud_drives::CloudDriveStatus;

    use super::super::fakes::{Fixture, spec};
    use super::*;

    #[tokio::test]
    async fn mounts_reusing_the_old_folder() {
        let fx = Fixture::new();
        let d = fx.connected("Drive", Some("/DATA/Volumes/Drive"));
        let view = MountCloudDrive::new(fx.deps()).execute(d.id).await.unwrap();
        assert!(view.status.is_mounted());
        assert_eq!(fx.mounter.calls(), ["mount Drive reuse=/DATA/Volumes/Drive"]);
    }

    #[tokio::test]
    async fn failures_and_missing_tools_are_states() {
        let fx = Fixture::new();
        let d = fx.connected("Broken", None);
        let uc = MountCloudDrive::new(fx.deps());
        let view = uc.execute(d.id).await.unwrap();
        assert!(matches!(view.status, CloudDriveStatus::Failed(m) if m.contains("invalid_grant")));
        *fx.mounter.missing.lock().unwrap() = vec!["fuse3"];
        let view = uc.execute(d.id).await.unwrap();
        assert_eq!(view.status, CloudDriveStatus::HelperMissing(vec!["fuse3"]));
    }

    #[tokio::test]
    async fn not_connected_is_a_conflict() {
        let fx = Fixture::new();
        let d = fx.repo.seed(spec("Drive"), None);
        assert!(matches!(
            MountCloudDrive::new(fx.deps()).execute(d.id).await,
            Err(DomainError::Conflict(_))
        ));
        assert!(fx.mounter.calls().is_empty());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_requests_mount_once() {
        let fx = Fixture::new();
        fx.mounter.set_delay(Duration::from_millis(20));
        let d = fx.connected("Drive", None);
        let uc = MountCloudDrive::new(fx.deps());
        let tasks: Vec<_> = (0..8)
            .map(|_| {
                let uc = uc.clone();
                tokio::spawn(async move { uc.execute(d.id).await })
            })
            .collect();
        let (mut ok, mut conflicts) = (0, 0);
        for t in tasks {
            match t.await.unwrap() {
                Ok(_) => ok += 1,
                Err(DomainError::Conflict(_)) => conflicts += 1,
                Err(e) => panic!("unexpected {e}"),
            }
        }
        assert_eq!((ok, conflicts), (1, 7));
        assert_eq!(fx.mounter.calls().len(), 1);
    }
}
