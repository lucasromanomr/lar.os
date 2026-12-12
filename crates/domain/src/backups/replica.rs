//! A second encrypted repository, kept independently of the local plan.

use super::{BackupRepo, PlanId, Retention, SnapshotId};
use crate::{DomainError, cloud_drives::CloudDriveId};
use async_trait::async_trait;
use std::time::SystemTime;

/// A directory chosen by the server and never accepted from an HTTP request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplicaFolder(String);

impl ReplicaFolder {
    /// Only the database's random 128-bit key can become part of a remote path.
    pub fn from_key(key: &str) -> Result<Self, DomainError> {
        if key.len() != 32 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(DomainError::Invalid("invalid replica key".into()));
        }
        Ok(Self(format!("LarOS Backups/replica-{key}")))
    }

    /// Relative to the selected drive.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Stored policy and cumulative progress for its current destination.
#[derive(Debug, Clone)]
pub struct ReplicaStatus {
    pub drive: CloudDriveId,
    pub name: String,
    pub folder: ReplicaFolder,
    pub keep_last: u16,
    pub sent: u32,
    pub missed: u32,
    pub pending: u32,
    pub last_sent: Option<SystemTime>,
    pub retry_at: Option<SystemTime>,
}

/// Reject an unbounded history or a policy which keeps no remote copies.
pub fn validate_replica_retention(keep: u16) -> Result<(), DomainError> {
    if !(1..=Retention::MAX).contains(&keep) {
        return Err(DomainError::invalid(
            "backup_replica_retention",
            "choose 1 to 100 copies",
        ));
    }
    Ok(())
}

/// Durable per-plan queue, populated atomically on successful local runs.
#[async_trait]
pub trait ReplicaStore: Send + Sync {
    async fn status(&self, id: PlanId) -> Result<Option<ReplicaStatus>, DomainError>;
    async fn enable(&self, id: PlanId, drive: CloudDriveId, keep: u16) -> Result<(), DomainError>;
    async fn disable(&self, id: PlanId) -> Result<(), DomainError>;
    /// Oldest pending plan eligible for another attempt.
    async fn due(&self, now: SystemTime) -> Result<Option<PlanId>, DomainError>;
    async fn next(&self, id: PlanId) -> Result<Option<SnapshotId>, DomainError>;
    /// Acknowledge one successful transfer or an item no longer on disk.
    async fn complete(
        &self,
        id: PlanId,
        snapshot: &SnapshotId,
        sent: Option<SystemTime>,
    ) -> Result<(), DomainError>;
    async fn defer(&self, id: PlanId, retry: SystemTime) -> Result<(), DomainError>;
}

/// Encrypt and send exactly one snapshot to an existing account.
#[async_trait]
pub trait ReplicaTarget: Send + Sync {
    async fn writable(&self, drive: CloudDriveId) -> Result<(), DomainError>;
    async fn send(
        &self,
        source: &BackupRepo,
        snapshot: &SnapshotId,
        to: &ReplicaStatus,
    ) -> Result<(), DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_server_keys_and_bounded_retention() {
        assert!(ReplicaFolder::from_key("../../../../../../../../../../../").is_err());
        assert!(ReplicaFolder::from_key("abcdef0123456789abcdef0123456789").is_ok());
        assert!(validate_replica_retention(0).is_err());
        assert!(validate_replica_retention(101).is_err());
        assert!(validate_replica_retention(1).is_ok());
        assert!(validate_replica_retention(100).is_ok());
    }
}
