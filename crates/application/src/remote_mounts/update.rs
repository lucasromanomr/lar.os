use lar_domain::DomainError;
use lar_domain::remote_mounts::{RemoteMountId, RemoteMountPatch};

use super::{RemoteMountDeps, RemoteMountView};

/// Use case: change the settings of a remote mount.
#[derive(Debug, Clone)]
pub struct UpdateRemoteMount {
    deps: RemoteMountDeps,
}

impl UpdateRemoteMount {
    pub fn new(deps: RemoteMountDeps) -> Self {
        Self { deps }
    }

    /// Validates the patched settings first. When the share is mounted and
    /// the change touches what is mounted, it is unmounted (never forced: a
    /// busy share fails with `Conflict` and nothing changes), saved and
    /// mounted again. If saving fails, the old settings are mounted again.
    pub async fn execute(
        &self,
        id: RemoteMountId,
        patch: RemoteMountPatch,
    ) -> Result<RemoteMountView, DomainError> {
        let _guard = self.deps.acquire().await;
        let current = self.deps.repo.get(id).await?;
        let next = current.spec.patched(patch)?;
        let remount =
            current.spec.needs_remount(&next) && self.deps.view(current.clone()).await?.status.is_mounted();
        if !remount {
            let mut saved = self.deps.repo.update(id, &next).await?;
            if current.spec.name != next.name && saved.mount_point.is_some() {
                // The old folder is named after the old name: the next mount
                // must claim one under the new name instead of reusing it.
                self.deps.repo.set_mount_point(id, None).await?;
                saved.mount_point = None;
            }
            return self.deps.view(saved).await;
        }
        let unmounted = self.deps.unmount_now(current, false).await?.mount;
        match self.deps.repo.update(id, &next).await {
            Ok(saved) => self.deps.mount_now(saved).await,
            Err(e) => {
                // Best effort: put back what was there; its own failure is in the status.
                let _ = self.deps.mount_now(unmounted).await;
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::remote_mounts::{MountStatus, ShareKind};

    use super::super::fakes::{Fixture, smb_spec};
    use super::*;

    fn rename(to: &str) -> RemoteMountPatch {
        RemoteMountPatch {
            name: Some(to.into()),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn remounts_a_mounted_share_under_the_new_name() {
        let fx = Fixture::new();
        let m = fx.repo.seed(smb_spec("NAS"), Some("/DATA/Volumes/NAS"));
        fx.mounter.set_live(ShareKind::Smb, "/DATA/Volumes/NAS");
        let view = UpdateRemoteMount::new(fx.deps())
            .execute(m.id, rename("Home"))
            .await
            .unwrap();
        assert_eq!(view.mount.spec.name.as_str(), "Home");
        assert_eq!(view.status, MountStatus::Mounted("/DATA/Volumes/Home".into()));
        assert_eq!(
            fx.mounter.calls(),
            ["unmount /DATA/Volumes/NAS force=false", "mount Home"]
        );
    }

    #[tokio::test]
    async fn renaming_an_unmounted_entry_forgets_its_old_folder() {
        let fx = Fixture::new();
        // Mounted before a reboot: the folder is remembered, nothing is live.
        let m = fx.repo.seed(smb_spec("NAS"), Some("/DATA/Volumes/NAS"));
        let view = UpdateRemoteMount::new(fx.deps())
            .execute(m.id, rename("Home"))
            .await
            .unwrap();
        assert_eq!(view.mount.mount_point, None);
        assert!(fx.mounter.calls().is_empty());
    }

    #[tokio::test]
    async fn auto_mount_alone_does_not_remount() {
        let fx = Fixture::new();
        let m = fx.repo.seed(smb_spec("NAS"), Some("/DATA/Volumes/NAS"));
        fx.mounter.set_live(ShareKind::Smb, "/DATA/Volumes/NAS");
        let patch = RemoteMountPatch {
            auto_mount: Some(false),
            ..Default::default()
        };
        let view = UpdateRemoteMount::new(fx.deps())
            .execute(m.id, patch)
            .await
            .unwrap();
        assert!(!view.mount.spec.auto_mount && view.status.is_mounted());
        assert!(fx.mounter.calls().is_empty());
    }

    #[tokio::test]
    async fn invalid_or_busy_changes_nothing() {
        let fx = Fixture::new();
        let m = fx.repo.seed(smb_spec("NAS"), Some("/DATA/Volumes/NAS"));
        fx.mounter.set_live(ShareKind::Smb, "/DATA/Volumes/NAS");
        let uc = UpdateRemoteMount::new(fx.deps());
        assert!(matches!(
            uc.execute(m.id, rename("../x")).await,
            Err(DomainError::Invalid(_))
        ));
        fx.mounter.set_busy(true);
        assert!(matches!(
            uc.execute(m.id, rename("Home")).await,
            Err(DomainError::Conflict(_))
        ));
        assert_eq!(fx.repo.all()[0].spec.name.as_str(), "NAS");
    }

    #[tokio::test]
    async fn name_clash_mounts_the_old_settings_again() {
        let fx = Fixture::new();
        let m = fx.repo.seed(smb_spec("NAS"), Some("/DATA/Volumes/NAS"));
        fx.repo.seed(smb_spec("Home"), None);
        fx.mounter.set_live(ShareKind::Smb, "/DATA/Volumes/NAS");
        let r = UpdateRemoteMount::new(fx.deps())
            .execute(m.id, rename("Home"))
            .await;
        assert!(matches!(r, Err(DomainError::Conflict(_))));
        assert_eq!(fx.mounter.calls().last().unwrap(), "mount NAS");
        assert!(fx.repo.all()[0].mount_point.is_some());
    }
}
