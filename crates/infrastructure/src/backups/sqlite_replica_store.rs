//! Delivery records are independent of the display history of local runs.

use super::{
    db,
    plan_row::{secs, time_of},
};
use async_trait::async_trait;
use lar_domain::{
    DomainError,
    backups::{PlanId, ReplicaFolder, ReplicaStatus, ReplicaStore, SnapshotId},
    cloud_drives::CloudDriveId,
};
use sqlx::SqlitePool;
use std::time::SystemTime;

/// Queues only successful runs via the backups_enqueue_replica trigger.
#[derive(Debug, Clone)]
pub struct SqliteReplicaStore(pub SqlitePool);

#[derive(sqlx::FromRow)]
struct Row {
    drive_id: i64,
    name: String,
    repo: String,
    keep_last: u16,
    sent: u32,
    missed: u32,
    pending: u32,
    last_sent: Option<i64>,
    retry_at: Option<i64>,
}

#[async_trait]
impl ReplicaStore for SqliteReplicaStore {
    async fn status(&self, id: PlanId) -> Result<Option<ReplicaStatus>, DomainError> {
        let row: Option<Row> = sqlx::query_as(
            "SELECT r.*, d.name, (SELECT COUNT(*) FROM backups_replica_queue q WHERE q.plan_id=r.plan_id) AS pending
             FROM backups_replicas r JOIN cloud_drives_entries d ON r.drive_id=d.id WHERE r.plan_id=?")
            .bind(id.0).fetch_optional(&self.0).await.map_err(db)?;
        row.map(|row| {
            Ok(ReplicaStatus {
                drive: row.drive_id,
                name: row.name,
                folder: ReplicaFolder::from_key(&row.repo)?,
                keep_last: row.keep_last,
                sent: row.sent,
                missed: row.missed,
                pending: row.pending,
                last_sent: row.last_sent.map(time_of),
                retry_at: row.retry_at.map(time_of),
            })
        })
        .transpose()
    }

    async fn enable(&self, id: PlanId, drive: CloudDriveId, keep: u16) -> Result<(), DomainError> {
        let result=sqlx::query(
            "INSERT INTO backups_replicas(plan_id, drive_id, keep_last) VALUES(?,?,?)
             ON CONFLICT(plan_id) DO UPDATE SET keep_last=excluded.keep_last WHERE drive_id=excluded.drive_id")
            .bind(id.0).bind(drive).bind(keep).execute(&self.0).await.map_err(db)?;
        if result.rows_affected() == 0 {
            return Err(DomainError::conflict(
                "backup_replica_assigned",
                "disable the current replica first",
            ));
        }
        Ok(())
    }

    async fn disable(&self, id: PlanId) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM backups_replicas WHERE plan_id=?")
            .bind(id.0)
            .execute(&self.0)
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn due(&self, now: SystemTime) -> Result<Option<PlanId>, DomainError> {
        Ok(sqlx::query_scalar(
            "SELECT r.plan_id FROM backups_replica_queue q JOIN backups_replicas r ON q.plan_id=r.plan_id
             WHERE r.retry_at IS NULL OR r.retry_at <= ? ORDER BY q.id LIMIT 1",
        )
        .bind(secs(now))
        .fetch_optional(&self.0)
        .await
        .map_err(db)?
        .map(PlanId))
    }

    async fn next(&self, id: PlanId) -> Result<Option<SnapshotId>, DomainError> {
        let value: Option<String> = sqlx::query_scalar(
            "SELECT snapshot FROM backups_replica_queue WHERE plan_id=? ORDER BY id LIMIT 1",
        )
        .bind(id.0)
        .fetch_optional(&self.0)
        .await
        .map_err(db)?;
        value.as_deref().map(SnapshotId::parse).transpose()
    }

    async fn complete(
        &self,
        id: PlanId,
        snapshot: &SnapshotId,
        sent: Option<SystemTime>,
    ) -> Result<(), DomainError> {
        let mut tx = self.0.begin().await.map_err(db)?;
        let result = sqlx::query("DELETE FROM backups_replica_queue WHERE plan_id=? AND snapshot=?")
            .bind(id.0)
            .bind(snapshot.as_str())
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        if result.rows_affected() == 1 {
            sqlx::query(
                "UPDATE backups_replicas SET sent=sent+?, missed=missed+?,
                         last_sent=COALESCE(?,last_sent), retry_at=NULL WHERE plan_id=?",
            )
            .bind(sent.is_some())
            .bind(sent.is_none())
            .bind(sent.map(secs))
            .bind(id.0)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }
        tx.commit().await.map_err(db)
    }

    async fn defer(&self, id: PlanId, retry: SystemTime) -> Result<(), DomainError> {
        sqlx::query("UPDATE backups_replicas SET retry_at=? WHERE plan_id=?")
            .bind(secs(retry))
            .bind(id.0)
            .execute(&self.0)
            .await
            .map_err(db)?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "sqlite_replica_tests.rs"]
mod tests;
