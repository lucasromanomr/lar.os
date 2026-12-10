use lar_domain::DomainError;
use lar_domain::remote_mounts::RemoteMountId;

use super::{RemoteMountDeps, RemoteMountView};

/// Use case: mount a saved remote mount now.
#[derive(Debug, Clone)]
pub struct MountRemote {
    deps: RemoteMountDeps,
}

impl MountRemote {
    pub fn new(deps: RemoteMountDeps) -> Self {
        Self { deps }
    }

    /// `Conflict` when already mounted. A failed attempt comes back as the
    /// status, not as an error.
    pub async fn execute(&self, id: RemoteMountId) -> Result<RemoteMountView, DomainError> {
        let _guard = self.deps.acquire().await;
        let mount = self.deps.repo.get(id).await?;
        self.deps.mount_now(mount).await
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use lar_domain::remote_mounts::{MountStatus, ShareKind};

    use super::super::fakes::{Fixture, smb_spec};
    use super::*;

    #[tokio::test]
    async fn mounts_and_reuses_the_stale_folder() {
        let fx = Fixture::new();
        // Left behind by a reboot: stored, but not in the live table.
        let m = fx.repo.seed(smb_spec("NAS"), Some("/DATA/Volumes/NAS"));
        let view = MountRemote::new(fx.deps()).execute(m.id).await.unwrap();
        assert!(view.status.is_mounted());
        assert_eq!(fx.mounter.calls(), ["mount NAS reuse=/DATA/Volumes/NAS"]);
    }

    #[tokio::test]
    async fn missing_helper_is_a_status() {
        let fx = Fixture::new();
        fx.mounter.set_helper(ShareKind::Smb, false);
        let m = fx.repo.seed(smb_spec("NAS"), None);
        let view = MountRemote::new(fx.deps()).execute(m.id).await.unwrap();
        assert_eq!(view.status, MountStatus::HelperMissing(ShareKind::Smb));
    }

    #[tokio::test]
    async fn unknown_id_is_not_found() {
        let fx = Fixture::new();
        assert!(matches!(
            MountRemote::new(fx.deps()).execute(9).await,
            Err(DomainError::NotFound(_))
        ));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_requests_mount_once() {
        let fx = Fixture::new();
        fx.mounter.set_delay(Duration::from_millis(20));
        let m = fx.repo.seed(smb_spec("NAS"), None);
        let uc = MountRemote::new(fx.deps());
        let tasks: Vec<_> = (0..8)
            .map(|_| {
                let uc = uc.clone();
                tokio::spawn(async move { uc.execute(m.id).await })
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
