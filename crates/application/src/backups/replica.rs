//! Administrative controls for the optional second copy of a saved backup plan.

use super::{Activity, BackupDeps, replica_delivery::dispatch};
use lar_domain::{
    DomainError,
    backups::{PlanId, ReplicaStatus, ReplicaStore, ReplicaTarget, validate_replica_retention},
    cloud_drives::CloudDriveId,
};
use std::sync::Arc;

/// Ports available when backups can use the server's connected drives.
#[derive(Clone)]
pub struct ReplicaPorts {
    pub store: Arc<dyn ReplicaStore>,
    pub target: Arc<dyn ReplicaTarget>,
}

impl std::fmt::Debug for ReplicaPorts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReplicaPorts").finish_non_exhaustive()
    }
}

/// Controls an independent encrypted copy in an existing Drive connection.
#[derive(Clone, Debug)]
pub struct ManageReplica(pub BackupDeps);

impl ManageReplica {
    fn ports(&self) -> Result<&ReplicaPorts, DomainError> {
        self.0
            .replica
            .as_ref()
            .ok_or(DomainError::Unavailable("backup replica"))
    }

    /// Current target and progress, separate from the local run.
    pub async fn status(&self, id: PlanId) -> Result<Option<ReplicaStatus>, DomainError> {
        self.0.plan(id).await?;
        self.ports()?.store.status(id).await
    }

    /// True only when the current backup reservation is sending this plan.
    pub fn sending(&self, id: PlanId) -> bool {
        self.0.activity.sending(id)
    }

    /// Configure this connection for future successful local runs.
    pub async fn enable(&self, id: PlanId, drive: CloudDriveId, keep_last: u16) -> Result<(), DomainError> {
        validate_replica_retention(keep_last)?;
        let _busy = Activity::claim(&self.0.activity)?;
        self.0.plan(id).await?;
        let ports = self.ports()?;
        ports.target.writable(drive).await?;
        ports.store.enable(id, drive, keep_last).await
    }

    /// Discard pending transfers. Previously delivered copies stay on Drive.
    pub async fn disable(&self, id: PlanId) -> Result<(), DomainError> {
        let _busy = Activity::claim(&self.0.activity)?;
        self.0.plan(id).await?;
        self.ports()?.store.disable(id).await
    }

    /// Resume outstanding items without creating another local backup.
    pub async fn retry(&self, id: PlanId) -> Result<(), DomainError> {
        dispatch(&self.0, id, true).await
    }
}
