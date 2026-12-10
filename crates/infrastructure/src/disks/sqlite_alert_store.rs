use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::disks::{AlertStore, DiskAlert, DiskName, HealthStatus, NewDiskAlert};
use sqlx::SqlitePool;

/// Disk alerts in the `disks_alerts` table.
#[derive(Debug, Clone)]
pub struct SqliteAlertStore {
    pool: SqlitePool,
}

impl SqliteAlertStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    disk: String,
    model: Option<String>,
    serial: Option<String>,
    previous: String,
    current: String,
    issues: String,
    created_at: i64,
    dismissed: bool,
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

/// Unix seconds; times before 1970 read as 0.
fn unix(t: SystemTime) -> i64 {
    let secs = t
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs();
    i64::try_from(secs).unwrap_or(i64::MAX)
}

fn status(s: &str) -> Result<HealthStatus, DomainError> {
    HealthStatus::parse(s).ok_or_else(|| DomainError::external("stored disk alert", format!("status {s}")))
}

impl TryFrom<Row> for DiskAlert {
    type Error = DomainError;

    fn try_from(r: Row) -> Result<Self, DomainError> {
        Ok(Self {
            id: r.id,
            disk: DiskName::parse(&r.disk).map_err(|e| DomainError::external("stored disk alert", e))?,
            model: r.model,
            serial: r.serial,
            previous: status(&r.previous)?,
            current: status(&r.current)?,
            issues: r
                .issues
                .split(',')
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect(),
            created_at: SystemTime::UNIX_EPOCH
                + Duration::from_secs(u64::try_from(r.created_at).unwrap_or(0)),
            dismissed: r.dismissed,
        })
    }
}

#[async_trait]
impl AlertStore for SqliteAlertStore {
    async fn record(&self, a: NewDiskAlert) -> Result<DiskAlert, DomainError> {
        let row: Row = sqlx::query_as(
            "INSERT INTO disks_alerts (disk, model, serial, previous, current, issues, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)
             RETURNING id, disk, model, serial, previous, current, issues, created_at, dismissed",
        )
        .bind(a.disk.as_str())
        .bind(a.model)
        .bind(a.serial)
        .bind(a.previous.as_str())
        .bind(a.current.as_str())
        .bind(a.issues.join(","))
        .bind(unix(a.created_at))
        .fetch_one(&self.pool)
        .await
        .map_err(db)?;
        row.try_into()
    }

    async fn recent(&self, limit: u32) -> Result<Vec<DiskAlert>, DomainError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT id, disk, model, serial, previous, current, issues, created_at, dismissed
             FROM disks_alerts ORDER BY id DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        rows.into_iter().map(TryInto::try_into).collect()
    }

    async fn dismiss(&self, id: i64) -> Result<(), DomainError> {
        let done = sqlx::query("UPDATE disks_alerts SET dismissed = 1 WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(DomainError::NotFound(format!("alert {id}")));
        }
        Ok(())
    }

    async fn last_status(&self, disk: &DiskName) -> Result<Option<HealthStatus>, DomainError> {
        let current: Option<String> =
            sqlx::query_scalar("SELECT current FROM disks_alerts WHERE disk = ? ORDER BY id DESC LIMIT 1")
                .bind(disk.as_str())
                .fetch_optional(&self.pool)
                .await
                .map_err(db)?;
        current.as_deref().map(status).transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn alert(disk: &str, current: HealthStatus) -> NewDiskAlert {
        NewDiskAlert {
            disk: DiskName::parse(disk).unwrap(),
            model: Some("WD Red".into()),
            serial: None,
            previous: HealthStatus::Healthy,
            current,
            issues: vec!["reallocated_sectors".into(), "high_temperature".into()],
            created_at: SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        }
    }

    #[tokio::test]
    async fn records_lists_and_dismisses() {
        let store = SqliteAlertStore::new(db::memory().await.unwrap());
        let first = store.record(alert("sda", HealthStatus::Warning)).await.unwrap();
        assert_eq!(first.issues, ["reallocated_sectors", "high_temperature"]);
        assert_eq!(first.created_at, alert("sda", HealthStatus::Warning).created_at);
        store.record(alert("sda", HealthStatus::Failing)).await.unwrap();
        store.record(alert("sdb", HealthStatus::Warning)).await.unwrap();

        let recent = store.recent(2).await.unwrap();
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].disk.as_str(), "sdb");

        store.dismiss(first.id).await.unwrap();
        let all = store.recent(10).await.unwrap();
        assert!(all.iter().find(|a| a.id == first.id).unwrap().dismissed);
        assert!(matches!(store.dismiss(999).await, Err(DomainError::NotFound(_))));
    }

    #[tokio::test]
    async fn last_status_is_the_newest_alert_of_that_disk() {
        let store = SqliteAlertStore::new(db::memory().await.unwrap());
        let sda = DiskName::parse("sda").unwrap();
        assert_eq!(store.last_status(&sda).await.unwrap(), None);
        store.record(alert("sda", HealthStatus::Warning)).await.unwrap();
        store.record(alert("sda", HealthStatus::Failing)).await.unwrap();
        store.record(alert("sdb", HealthStatus::Warning)).await.unwrap();
        assert_eq!(
            store.last_status(&sda).await.unwrap(),
            Some(HealthStatus::Failing)
        );
    }
}
