use lar_domain::DomainError;
use lar_domain::remote_mounts::RemoteMountSpec;

use super::{RemoteMountDeps, RemoteMountView};

/// Use case: save a new remote mount and mount it right away.
#[derive(Debug, Clone)]
pub struct CreateRemoteMount {
    deps: RemoteMountDeps,
}

impl CreateRemoteMount {
    pub fn new(deps: RemoteMountDeps) -> Self {
        Self { deps }
    }

    /// Saves `spec` (`Conflict` on a duplicate name) and tries to mount it.
    /// A failed mount still keeps the entry; the status says why, and the
    /// user can fix it with an update.
    pub async fn execute(&self, spec: RemoteMountSpec) -> Result<RemoteMountView, DomainError> {
        let _guard = self.deps.acquire().await;
        let saved = self.deps.repo.insert(&spec).await?;
        self.deps.mount_now(saved).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::remote_mounts::MountStatus;

    use super::super::fakes::{Fixture, smb_spec};
    use super::*;

    #[tokio::test]
    async fn saves_and_mounts() {
        let fx = Fixture::new();
        let view = CreateRemoteMount::new(fx.deps())
            .execute(smb_spec("NAS"))
            .await
            .unwrap();
        assert_eq!(view.status, MountStatus::Mounted("/DATA/Volumes/NAS".into()));
        assert_eq!(
            fx.repo.all()[0].mount_point.as_deref(),
            Some("/DATA/Volumes/NAS".as_ref())
        );
        assert_eq!(fx.mounter.calls(), ["mount NAS"]);
    }

    #[tokio::test]
    async fn keeps_the_entry_when_the_mount_fails() {
        let fx = Fixture::new();
        fx.mounter.fail_with("mount error(13): Permission denied");
        let view = CreateRemoteMount::new(fx.deps())
            .execute(smb_spec("NAS"))
            .await
            .unwrap();
        let MountStatus::Failed(e) = view.status else {
            panic!("expected a failure, got {:?}", view.status);
        };
        assert!(e.contains("Permission denied"));
        assert_eq!(fx.repo.all().len(), 1);
        assert_eq!(fx.repo.all()[0].mount_point, None);
    }

    #[tokio::test]
    async fn duplicate_names_conflict_without_mounting() {
        let fx = Fixture::new();
        fx.repo.seed(smb_spec("NAS"), None);
        let r = CreateRemoteMount::new(fx.deps()).execute(smb_spec("NAS")).await;
        assert!(matches!(r, Err(DomainError::Conflict(_))));
        assert!(fx.mounter.calls().is_empty());
    }
}
