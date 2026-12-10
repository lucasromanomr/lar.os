use lar_domain::DomainError;
use lar_domain::remote_mounts::RemoteMountId;

use super::RemoteMountDeps;

/// Use case: unmount (when mounted) and forget a remote mount.
#[derive(Debug, Clone)]
pub struct DeleteRemoteMount {
    deps: RemoteMountDeps,
}

impl DeleteRemoteMount {
    pub fn new(deps: RemoteMountDeps) -> Self {
        Self { deps }
    }

    /// Nothing is deleted when the unmount fails (busy and not `force`d).
    pub async fn execute(&self, id: RemoteMountId, force: bool) -> Result<(), DomainError> {
        let _guard = self.deps.acquire().await;
        let mount = self.deps.repo.get(id).await?;
        if self.deps.view(mount.clone()).await?.status.is_mounted() {
            self.deps.unmount_now(mount, force).await?;
        }
        self.deps.repo.delete(id).await?;
        self.deps.forget(id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::remote_mounts::ShareKind;

    use super::super::fakes::{Fixture, smb_spec};
    use super::*;

    #[tokio::test]
    async fn unmounts_then_deletes() {
        let fx = Fixture::new();
        let m = fx.repo.seed(smb_spec("NAS"), Some("/DATA/Volumes/NAS"));
        fx.mounter.set_live(ShareKind::Smb, "/DATA/Volumes/NAS");
        DeleteRemoteMount::new(fx.deps())
            .execute(m.id, false)
            .await
            .unwrap();
        assert!(fx.repo.all().is_empty());
        assert_eq!(fx.mounter.calls(), ["unmount /DATA/Volumes/NAS force=false"]);
    }

    #[tokio::test]
    async fn busy_share_is_kept() {
        let fx = Fixture::new();
        let m = fx.repo.seed(smb_spec("NAS"), Some("/DATA/Volumes/NAS"));
        fx.mounter.set_live(ShareKind::Smb, "/DATA/Volumes/NAS");
        fx.mounter.set_busy(true);
        let r = DeleteRemoteMount::new(fx.deps()).execute(m.id, false).await;
        assert!(matches!(r, Err(DomainError::Conflict(_))));
        assert_eq!(fx.repo.all().len(), 1);
    }

    #[tokio::test]
    async fn deletes_an_unmounted_entry_without_touching_the_table() {
        let fx = Fixture::new();
        let m = fx.repo.seed(smb_spec("NAS"), None);
        DeleteRemoteMount::new(fx.deps())
            .execute(m.id, false)
            .await
            .unwrap();
        assert!(fx.mounter.calls().is_empty());
        assert!(matches!(
            DeleteRemoteMount::new(fx.deps()).execute(m.id, false).await,
            Err(DomainError::NotFound(_))
        ));
    }
}
