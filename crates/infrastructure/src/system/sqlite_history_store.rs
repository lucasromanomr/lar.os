//! Usage history in the `system_history` table.

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::system::{HistoryPoint, HistoryStore};
use sqlx::SqlitePool;

/// One row a minute; reads average whole buckets in SQL so a week is 168 rows, not 10 080.
#[derive(Debug, Clone)]
pub struct SqliteHistoryStore {
    pool: SqlitePool,
}

impl SqliteHistoryStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    at: i64,
    cpu_percent: f64,
    memory_percent: f64,
    temperature_celsius: Option<f64>,
    rx_bytes_per_sec: i64,
    tx_bytes_per_sec: i64,
    lar_cpu_percent: f64,
    lar_memory_bytes: i64,
}

#[allow(clippy::cast_possible_truncation)] // stored from f32 values
impl From<Row> for HistoryPoint {
    fn from(r: Row) -> Self {
        let bytes = |n: i64| u64::try_from(n).unwrap_or(0);
        Self {
            at: r.at,
            cpu_percent: r.cpu_percent as f32,
            memory_percent: r.memory_percent as f32,
            temperature_celsius: r.temperature_celsius.map(|t| t as f32),
            rx_bytes_per_sec: bytes(r.rx_bytes_per_sec),
            tx_bytes_per_sec: bytes(r.tx_bytes_per_sec),
            lar_cpu_percent: r.lar_cpu_percent as f32,
            lar_memory_bytes: bytes(r.lar_memory_bytes),
        }
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl HistoryStore for SqliteHistoryStore {
    async fn add(&self, p: &HistoryPoint) -> Result<(), DomainError> {
        let int = |n: u64| i64::try_from(n).unwrap_or(i64::MAX);
        sqlx::query(
            "INSERT OR REPLACE INTO system_history (at, cpu_percent, memory_percent, temperature_celsius, \
             rx_bytes_per_sec, tx_bytes_per_sec, lar_cpu_percent, lar_memory_bytes) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(p.at)
        .bind(f64::from(p.cpu_percent))
        .bind(f64::from(p.memory_percent))
        .bind(p.temperature_celsius.map(f64::from))
        .bind(int(p.rx_bytes_per_sec))
        .bind(int(p.tx_bytes_per_sec))
        .bind(f64::from(p.lar_cpu_percent))
        .bind(int(p.lar_memory_bytes))
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn read(&self, since: i64, bucket: i64) -> Result<Vec<HistoryPoint>, DomainError> {
        let bucket = bucket.max(1);
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT (at / ?1) * ?1 AS at, AVG(cpu_percent) AS cpu_percent, \
             AVG(memory_percent) AS memory_percent, AVG(temperature_celsius) AS temperature_celsius, \
             CAST(AVG(rx_bytes_per_sec) AS INTEGER) AS rx_bytes_per_sec, \
             CAST(AVG(tx_bytes_per_sec) AS INTEGER) AS tx_bytes_per_sec, \
             AVG(lar_cpu_percent) AS lar_cpu_percent, \
             CAST(AVG(lar_memory_bytes) AS INTEGER) AS lar_memory_bytes \
             FROM system_history WHERE at >= ?2 GROUP BY at / ?1 ORDER BY 1",
        )
        .bind(bucket)
        .bind(since)
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        Ok(rows.into_iter().map(HistoryPoint::from).collect())
    }

    async fn prune(&self, before: i64) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM system_history WHERE at < ?")
            .bind(before)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn point(at: i64, cpu: f32, temp: Option<f32>) -> HistoryPoint {
        HistoryPoint {
            at,
            cpu_percent: cpu,
            memory_percent: 50.0,
            temperature_celsius: temp,
            rx_bytes_per_sec: 100,
            tx_bytes_per_sec: 10,
            lar_cpu_percent: 1.0,
            lar_memory_bytes: 30,
        }
    }

    #[tokio::test]
    async fn averages_whole_buckets_and_forgets_old_points() {
        let store = SqliteHistoryStore::new(db::memory().await.unwrap());
        for (at, cpu, temp) in [
            (0, 99.0, None),
            (300, 10.0, Some(40.0)),
            (360, 30.0, None),
            (600, 5.0, Some(50.0)),
        ] {
            store.add(&point(at, cpu, temp)).await.unwrap();
        }
        let read = store.read(300, 300).await.unwrap();
        assert_eq!(read.iter().map(|p| p.at).collect::<Vec<_>>(), [300, 600]);
        assert!((read[0].cpu_percent - 20.0).abs() < 0.01);
        assert_eq!(read[0].temperature_celsius, Some(40.0));
        assert_eq!(read[0].rx_bytes_per_sec, 100);
        store.prune(600).await.unwrap();
        assert_eq!(store.read(0, 60).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn the_same_minute_is_kept_once() {
        let store = SqliteHistoryStore::new(db::memory().await.unwrap());
        store.add(&point(60, 1.0, None)).await.unwrap();
        store.add(&point(60, 3.0, None)).await.unwrap();
        let read = store.read(0, 60).await.unwrap();
        assert_eq!(read.len(), 1);
        assert!((read[0].cpu_percent - 3.0).abs() < 0.01);
    }
}
