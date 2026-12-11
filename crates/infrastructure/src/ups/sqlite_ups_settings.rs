//! SQLite adapter for the UPS settings (`ups_settings`, one row; defaults until saved).

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::ups::{UpsSettings, UpsSettingsStore};
use sqlx::SqlitePool;

/// The settings row.
#[derive(Debug, Clone)]
pub struct SqliteUpsSettings {
    pool: SqlitePool,
}

impl SqliteUpsSettings {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl UpsSettingsStore for SqliteUpsSettings {
    async fn get(&self) -> Result<UpsSettings, DomainError> {
        let row: Option<(bool, i64)> =
            sqlx::query_as("SELECT shutdown, shutdown_at FROM ups_settings WHERE id = 1")
                .fetch_optional(&self.pool)
                .await
                .map_err(db)?;
        Ok(row
            .and_then(|(shutdown, at)| UpsSettings::new(shutdown, u8::try_from(at).ok()?).ok())
            .unwrap_or_default())
    }

    async fn save(&self, s: UpsSettings) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT INTO ups_settings (id, shutdown, shutdown_at) VALUES (1, ?, ?)
             ON CONFLICT (id) DO UPDATE SET shutdown = excluded.shutdown, shutdown_at = excluded.shutdown_at",
        )
        .bind(s.shutdown)
        .bind(i64::from(s.shutdown_at))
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
    async fn defaults_then_saved() {
        let store = SqliteUpsSettings::new(db::memory().await.unwrap());
        assert_eq!(store.get().await.unwrap(), UpsSettings::default());
        store.save(UpsSettings::new(false, 50).unwrap()).await.unwrap();
        assert_eq!(store.get().await.unwrap(), UpsSettings::new(false, 50).unwrap());
    }
}
