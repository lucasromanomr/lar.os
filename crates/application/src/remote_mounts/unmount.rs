use lar_domain::DomainError;
use lar_domain::remote_mounts::RemoteMountId;

use super::{RemoteMountDeps, RemoteMountView};

/// Use case: unmount a remote mount, keeping its settings.
#[derive(Debug, Clone)]
pub struct UnmountRemote {
    deps: RemoteMountDeps,
}

impl UnmountRemote {
    pub fn new(deps: RemoteMountDeps) -> Self {
        Self { deps }
    }

    /// `Conflict` when not mounted, or when busy and not `force`d.
    pub async fn execute(&self, id: RemoteMountId, force: bool) -> Result<RemoteMountView, DomainError> {
        let _guard = self.deps.acquire().await;
        let mount = self.deps.repo.get(id).await?;
        self.deps.unmount_now(mount, force).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::remote_mounts::{MountStatus, ShareKind};

    use super::super::fakes::{Fixture, smb_spec};
    use super::*;

    #[tokio::test]
    async fn unmounts_and_clears_the_folder() {
        let fx = Fixture::new();
        let m = fx.repo.seed(smb_spec("NAS"), Some("/DATA/Volumes/NAS"));
        fx.mounter.set_live(ShareKind::Smb, "/DATA/Volumes/NAS");
        let view = UnmountRemote::new(fx.deps()).execute(m.id, false).await.unwrap();
        assert_eq!(view.status, MountStatus::Unmounted);
        assert_eq!(fx.repo.all()[0].mount_point, None);
        assert_eq!(fx.mounter.calls(), ["unmount /DATA/Volumes/NAS force=false"]);
    }

    #[tokio::test]
    async fn not_mounted_and_busy_are_conflicts() {
        let fx = Fixture::new();
        let m = fx.repo.seed(smb_spec("NAS"), Some("/DATA/Volumes/NAS"));
        let uc = UnmountRemote::new(fx.deps());
        assert!(matches!(
            uc.execute(m.id, false).await,
            Err(DomainError::Conflict(_))
        ));
        fx.mounter.set_live(ShareKind::Smb, "/DATA/Volumes/NAS");
        fx.mounter.set_busy(true);
        assert!(matches!(
            uc.execute(m.id, false).await,
            Err(DomainError::Conflict(_))
        ));
        // Forced: detached lazily.
        assert!(uc.execute(m.id, true).await.is_ok());
    }
}
