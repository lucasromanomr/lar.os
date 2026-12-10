use lar_domain::DomainError;
use lar_domain::cloud_drives::CloudDriveStatus;

use super::CloudDriveDeps;

/// What a pass of [`AutoMountCloudDrives`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CloudAutoMountOutcome {
    /// Names mounted in this pass.
    pub mounted: Vec<String>,
    /// Names that failed, with why. Worth another pass later (the network
    /// may not have been up yet).
    pub failed: Vec<(String, String)>,
}

/// Use case: mount every connected drive marked `auto_mount` that is not
/// mounted yet.
#[derive(Debug, Clone)]
pub struct AutoMountCloudDrives {
    deps: CloudDriveDeps,
}

impl AutoMountCloudDrives {
    pub fn new(deps: CloudDriveDeps) -> Self {
        Self { deps }
    }

    /// One pass. Takes the lock per drive, so user actions interleave, and
    /// reads each drive again under the lock. Checks `keep_going` before each
    /// drive; a mount already running is never cut halfway.
    pub async fn execute(
        &self,
        keep_going: &(dyn Fn() -> bool + Sync),
    ) -> Result<CloudAutoMountOutcome, DomainError> {
        let mut outcome = CloudAutoMountOutcome::default();
        for candidate in self.deps.repo.list().await? {
            if !keep_going() {
                break;
            }
            if !candidate.spec.auto_mount {
                continue;
            }
            let _guard = self.deps.acquire().await;
            let drive = match self.deps.repo.get(candidate.id).await {
                Ok(d) if d.spec.auto_mount => d,
                Ok(_) | Err(DomainError::NotFound(_)) => continue,
                Err(e) => return Err(e),
            };
            let current = self.deps.view(drive).await?;
            match current.status {
                CloudDriveStatus::Connected | CloudDriveStatus::Failed(_) => {}
                CloudDriveStatus::HelperMissing(missing) => {
                    let name = current.drive.spec.name.to_string();
                    outcome
                        .failed
                        .push((name, format!("{} not installed", missing.join(", "))));
                    continue;
                }
                _ => continue,
            }
            let name = current.drive.spec.name.to_string();
            // A dead mount from before a crash of the Lar is detached by the mounter.
            match self.deps.mount_now(current.drive).await?.status {
                CloudDriveStatus::Mounted(_) => outcome.mounted.push(name),
                CloudDriveStatus::Failed(why) => outcome.failed.push((name, why)),
                other => outcome.failed.push((name, format!("{other:?}"))),
            }
        }
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{Fixture, spec};
    use super::*;

    #[tokio::test]
    async fn mounts_connected_auto_drives_only() {
        let fx = Fixture::new();
        fx.connected("A", None);
        fx.connected("Broken", None);
        fx.repo.seed(spec("NotConnected"), None);
        let mut manual = spec("Manual");
        manual.auto_mount = false;
        let m = fx.repo.seed(manual, None);
        fx.configs.connect(m.id);
        let outcome = AutoMountCloudDrives::new(fx.deps())
            .execute(&|| true)
            .await
            .unwrap();
        assert_eq!(outcome.mounted, ["A"]);
        assert_eq!(outcome.failed.len(), 1);
        assert_eq!(outcome.failed[0].0, "Broken");
        assert_eq!(fx.mounter.calls().len(), 2);
    }

    #[tokio::test]
    async fn stops_when_asked() {
        let fx = Fixture::new();
        fx.connected("A", None);
        let outcome = AutoMountCloudDrives::new(fx.deps())
            .execute(&|| false)
            .await
            .unwrap();
        assert_eq!(outcome, CloudAutoMountOutcome::default());
    }
}
