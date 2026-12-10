use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::docker_space::{AutoClean, AutoCleanStore};
use sqlx::SqlitePool;

/// The weekly cleanup's switch in the one-row `docker_space_auto_clean` table.
#[derive(Debug, Clone)]
pub struct SqliteAutoCleanStore {
    pool: SqlitePool,
}

impl SqliteAutoCleanStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    enabled: bool,
    last_run_at: Option<i64>,
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

fn unix(t: SystemTime) -> i64 {
    t.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

#[async_trait]
impl AutoCleanStore for SqliteAutoCleanStore {
    async fn get(&self) -> Result<AutoClean, DomainError> {
        let row: Option<Row> =
            sqlx::query_as("SELECT enabled, last_run_at FROM docker_space_auto_clean WHERE id = 1")
                .fetch_optional(&self.pool)
                .await
                .map_err(db)?;
        Ok(row.map_or_else(AutoClean::default, |r| AutoClean {
            enabled: r.enabled,
            last_run: r
                .last_run_at
                .map(|s| SystemTime::UNIX_EPOCH + Duration::from_secs(u64::try_from(s).unwrap_or(0))),
        }))
    }

    async fn set_enabled(&self, enabled: bool) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT INTO docker_space_auto_clean (id, enabled) VALUES (1, ?)
             ON CONFLICT (id) DO UPDATE SET enabled = excluded.enabled",
        )
        .bind(enabled)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn record_run(&self, at: SystemTime) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT INTO docker_space_auto_clean (id, last_run_at) VALUES (1, ?)
             ON CONFLICT (id) DO UPDATE SET last_run_at = excluded.last_run_at",
        )
        .bind(unix(at))
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::db;

    #[tokio::test]
    async fn off_until_switched_on_and_keeps_the_last_run() {
        let store = SqliteAutoCleanStore::new(db::memory().await.unwrap());
        assert_eq!(store.get().await.unwrap(), AutoClean::default());
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        store.record_run(at).await.unwrap();
        store.set_enabled(true).await.unwrap();
        assert_eq!(
            store.get().await.unwrap(),
            AutoClean {
                enabled: true,
                last_run: Some(at)
            }
        );
        store.set_enabled(false).await.unwrap();
        assert_eq!(store.get().await.unwrap().last_run, Some(at));
    }
}
