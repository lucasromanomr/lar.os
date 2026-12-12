//! A plan's previous copies of one file. The same slot protects reads and
//! restores from concurrent repository pruning and deletion.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::backups::{BackupRepo, FileArchive, FileVersion, PlanId, SnapshotId};
use lar_domain::files::RelativePath;

use super::deps::repo_of;
use super::{Activity, BackupDeps};

/// Looks up and restores individual versions from saved plans.
#[derive(Clone)]
pub struct FileVersions {
    deps: BackupDeps,
    archive: Arc<dyn FileArchive>,
}

impl std::fmt::Debug for FileVersions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FileVersions").finish_non_exhaustive()
    }
}

impl FileVersions {
    /// Shares plan access and the backup activity slot with whole-item restores.
    pub fn new(deps: BackupDeps, archive: Arc<dyn FileArchive>) -> Self {
        Self { deps, archive }
    }

    async fn repository(&self, id: PlanId, path: &RelativePath) -> Result<BackupRepo, DomainError> {
        if path.is_root() {
            return Err(DomainError::Invalid("choose a file".into()));
        }
        let plan = self.deps.plan(id).await?;
        if path.below(&plan.folder).is_some() {
            return Err(DomainError::Forbidden);
        }
        Ok(repo_of(&plan))
    }

    /// List matching snapshots, even if the plan's source selection changed.
    pub async fn execute(&self, id: PlanId, path: &RelativePath) -> Result<Vec<FileVersion>, DomainError> {
        let _busy = Activity::claim(&self.deps.activity)?;
        let repo = self.repository(id, path).await?;
        self.archive.versions(&repo, path).await
    }

    /// Recover a separate copy and return the new relative path in Files.
    pub async fn restore(
        &self,
        id: PlanId,
        snapshot: &SnapshotId,
        path: &RelativePath,
    ) -> Result<RelativePath, DomainError> {
        let _busy = Activity::claim(&self.deps.activity)?;
        let repo = self.repository(id, path).await?;
        self.archive.restore_file(&repo, snapshot, path).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backups::fakes::{FakeEngine, world};
    use async_trait::async_trait;

    struct Unused;

    #[async_trait]
    impl FileArchive for Unused {
        async fn versions(&self, _: &BackupRepo, _: &RelativePath) -> Result<Vec<FileVersion>, DomainError> {
            panic!("invalid request reached archive")
        }
        async fn restore_file(
            &self,
            _: &BackupRepo,
            _: &SnapshotId,
            _: &RelativePath,
        ) -> Result<RelativePath, DomainError> {
            panic!("invalid request reached archive")
        }
    }

    #[tokio::test]
    async fn file_versions_respect_exclusive_access_and_release_after_errors() {
        let w = world(FakeEngine::default());
        let versions = FileVersions::new(w.deps.clone(), Arc::new(Unused));
        let file = RelativePath::parse("my.txt").unwrap();
        let busy = Activity::claim(&w.deps.activity).unwrap();
        let blocked = versions.execute(PlanId(1), &file).await.unwrap_err();
        assert_eq!(blocked.code(), Some("backup_already_running"));
        drop(busy);
        assert!(matches!(
            versions.execute(PlanId(1), &file).await,
            Err(DomainError::NotFound(_))
        ));
        assert!(!w.deps.activity.is_busy());
    }
}
