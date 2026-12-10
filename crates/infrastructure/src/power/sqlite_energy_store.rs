use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::power::{EnergyStore, HourEnergy};
use sqlx::SqlitePool;

/// Hourly energy totals in the `power_energy_hourly` table.
#[derive(Debug, Clone)]
pub struct SqliteEnergyStore {
    pool: SqlitePool,
}

impl SqliteEnergyStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl EnergyStore for SqliteEnergyStore {
    async fn add_hours(&self, hours: &[HourEnergy]) -> Result<(), DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        for h in hours {
            sqlx::query(
                "INSERT INTO power_energy_hourly (hour_start, wh) VALUES (?, ?)
                 ON CONFLICT (hour_start) DO UPDATE SET wh = wh + excluded.wh",
            )
            .bind(h.hour_start)
            .bind(h.wh)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }
        tx.commit().await.map_err(db)
    }

    async fn hours_between(&self, from: i64, to: i64) -> Result<Vec<HourEnergy>, DomainError> {
        let rows: Vec<(i64, f64)> = sqlx::query_as(
            "SELECT hour_start, wh FROM power_energy_hourly
             WHERE hour_start >= ? AND hour_start < ? ORDER BY hour_start",
        )
        .bind(from)
        .bind(to)
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        Ok(rows
            .into_iter()
            .map(|(hour_start, wh)| HourEnergy { hour_start, wh })
            .collect())
    }

    async fn prune_before(&self, before: i64) -> Result<u64, DomainError> {
        let done = sqlx::query("DELETE FROM power_energy_hourly WHERE hour_start < ?")
            .bind(before)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(done.rows_affected())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::db;

    #[tokio::test]
    async fn adds_to_existing_hours_reads_ranges_and_prunes() {
        let store = SqliteEnergyStore::new(db::memory().await.unwrap());
        store
            .add_hours(&[
                HourEnergy {
                    hour_start: 0,
                    wh: 1.5,
                },
                HourEnergy {
                    hour_start: 3600,
                    wh: 2.0,
                },
            ])
            .await
            .unwrap();
        // A restart in the middle of hour 3600 writes its second part later.
        store
            .add_hours(&[HourEnergy {
                hour_start: 3600,
                wh: 0.25,
            }])
            .await
            .unwrap();
        store
            .add_hours(&[HourEnergy {
                hour_start: 7200,
                wh: 4.0,
            }])
            .await
            .unwrap();
        assert_eq!(
            store.hours_between(3600, 7200).await.unwrap(),
            [HourEnergy {
                hour_start: 3600,
                wh: 2.25
            }]
        );
        assert_eq!(store.hours_between(0, 10_800).await.unwrap().len(), 3);
        assert_eq!(store.prune_before(3600).await.unwrap(), 1);
        assert_eq!(store.hours_between(0, 10_800).await.unwrap().len(), 2);
    }
}
