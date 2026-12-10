use lar_domain::DomainError;
use lar_domain::remote_mounts::MountStatus;

use super::RemoteMountDeps;

/// What a pass of [`AutoMountRemotes`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AutoMountOutcome {
    /// Names mounted in this pass.
    pub mounted: Vec<String>,
    /// Names that failed, with why. Worth another pass later (the network
    /// may not have been up yet).
    pub failed: Vec<(String, String)>,
}

/// Use case: mount every entry marked `auto_mount` that is not mounted yet.
#[derive(Debug, Clone)]
pub struct AutoMountRemotes {
    deps: RemoteMountDeps,
}

impl AutoMountRemotes {
    pub fn new(deps: RemoteMountDeps) -> Self {
        Self { deps }
    }

    /// One pass. Takes the lock per entry, so user actions interleave, and
    /// reads each entry again under the lock (it may have been changed or
    /// deleted meanwhile). Checks `keep_going` before each entry and stops
    /// when it says no; a mount already running is never cut halfway.
    pub async fn execute(
        &self,
        keep_going: &(dyn Fn() -> bool + Sync),
    ) -> Result<AutoMountOutcome, DomainError> {
        let mut outcome = AutoMountOutcome::default();
        for candidate in self.deps.repo.list().await? {
            if !keep_going() {
                break;
            }
            if !candidate.spec.auto_mount {
                continue;
            }
            let _guard = self.deps.acquire().await;
            // Shutdown may have come while a user action held the lock.
            if !keep_going() {
                break;
            }
            let mount = match self.deps.repo.get(candidate.id).await {
                Ok(m) if m.spec.auto_mount => m,
                Ok(_) | Err(DomainError::NotFound(_)) => continue,
                Err(e) => return Err(e),
            };
            if self.deps.view(mount.clone()).await?.status.is_mounted() {
                continue;
            }
            let name = mount.spec.name.to_string();
            let view = self.deps.mount_now(mount).await?;
            match view.status {
                MountStatus::Mounted(_) => outcome.mounted.push(name),
                MountStatus::Failed(why) => outcome.failed.push((name, why)),
                MountStatus::HelperMissing(kind) => outcome
                    .failed
                    .push((name, format!("{} is not installed", kind.helper_package()))),
                MountStatus::Unmounted => outcome.failed.push((name, "not mounted".into())),
            }
        }
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use lar_domain::remote_mounts::{RemoteMountSpec, ShareKind};

    use super::super::fakes::{Fixture, nfs_spec, smb_spec};
    use super::*;

    fn manual(name: &str) -> RemoteMountSpec {
        RemoteMountSpec {
            auto_mount: false,
            ..smb_spec(name)
        }
    }

    #[tokio::test]
    async fn mounts_only_auto_entries_not_yet_mounted() {
        let fx = Fixture::new();
        fx.repo.seed(smb_spec("A"), Some("/DATA/Volumes/A"));
        fx.mounter.set_live(ShareKind::Smb, "/DATA/Volumes/A");
        fx.repo.seed(manual("B"), None);
        fx.repo.seed(nfs_spec("C"), None);
        let out = AutoMountRemotes::new(fx.deps()).execute(&|| true).await.unwrap();
        assert_eq!(out.mounted, ["C"]);
        assert!(out.failed.is_empty());
        assert_eq!(fx.mounter.calls(), ["mount C"]);
    }

    #[tokio::test]
    async fn reports_failures_and_stops_when_asked() {
        let fx = Fixture::new();
        fx.repo.seed(smb_spec("A"), None);
        fx.repo.seed(smb_spec("B"), None);
        fx.mounter.fail_with("host is down");
        let out = AutoMountRemotes::new(fx.deps()).execute(&|| true).await.unwrap();
        assert_eq!(out.failed.len(), 2);
        assert!(out.failed[0].1.contains("host is down"));

        let fx = Fixture::new();
        fx.repo.seed(smb_spec("A"), None);
        fx.repo.seed(smb_spec("B"), None);
        let checks = AtomicUsize::new(0);
        let out = AutoMountRemotes::new(fx.deps())
            .execute(&|| checks.fetch_add(1, Ordering::SeqCst) < 2)
            .await
            .unwrap();
        assert_eq!(out.mounted, ["A"]);
    }

    #[tokio::test]
    async fn a_stop_that_comes_while_waiting_for_the_lock_mounts_nothing() {
        let fx = Fixture::new();
        fx.repo.seed(smb_spec("A"), None);
        let checks = AtomicUsize::new(0);
        // Yes before taking the lock, no once it is held.
        let out = AutoMountRemotes::new(fx.deps())
            .execute(&|| checks.fetch_add(1, Ordering::SeqCst) == 0)
            .await
            .unwrap();
        assert_eq!(out, AutoMountOutcome::default());
        assert!(fx.mounter.calls().is_empty());
    }

    #[tokio::test]
    async fn skips_an_entry_deleted_while_waiting_for_the_lock() {
        let fx = Fixture::new();
        let a = fx.repo.seed(smb_spec("A"), None);
        fx.repo.remove_on_get(a.id);
        let out = AutoMountRemotes::new(fx.deps()).execute(&|| true).await.unwrap();
        assert_eq!(out, AutoMountOutcome::default());
        assert!(fx.mounter.calls().is_empty());
    }
}
