//! Export a snapshot of an existing plan without restoring its contents.

use super::{Activity, BackupDeps, deps::repo_of};
use lar_domain::DomainError;
use lar_domain::backups::{BackupRepo, ExportFile, PlanId, SnapshotExporter, SnapshotId};
use lar_domain::cloud_drives::CloudDriveId;
use std::sync::Arc;

/// Shares the same reservation as retention, backup and restore operations.
#[derive(Debug, Clone)]
pub struct ExportSnapshot {
    deps: BackupDeps,
    exporter: Arc<dyn SnapshotExporter>,
}

impl ExportSnapshot {
    /// Uses the plan password stored on the server.
    pub fn new(deps: BackupDeps, exporter: Arc<dyn SnapshotExporter>) -> Self {
        Self { deps, exporter }
    }

    async fn repository(&self, plan: PlanId, id: &SnapshotId) -> Result<BackupRepo, DomainError> {
        let repo = repo_of(&self.deps.plan(plan).await?);
        if !self
            .deps
            .engine
            .snapshots(&repo)
            .await?
            .iter()
            .any(|s| s.id == *id)
        {
            return Err(DomainError::NotFound("backup snapshot".into()));
        }
        Ok(repo)
    }

    /// The export is independent of the source repository once prepared.
    pub async fn download(&self, plan: PlanId, id: &SnapshotId) -> Result<ExportFile, DomainError> {
        let _guard = Activity::claim(&self.deps.activity)?;
        let repo = self.repository(plan, id).await?;
        self.exporter.download(&repo, id).await
    }

    /// Only accepts an existing cloud drive id, never a remote path or credentials.
    pub async fn upload(
        &self,
        plan: PlanId,
        id: &SnapshotId,
        drive: CloudDriveId,
    ) -> Result<String, DomainError> {
        let _guard = Activity::claim(&self.deps.activity)?;
        let repo = self.repository(plan, id).await?;
        self.exporter.upload(&repo, id, drive).await
    }
}
