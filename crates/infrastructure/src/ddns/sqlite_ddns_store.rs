//! SQLite adapter for the DDNS setting (`ddns_settings`, one row).

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::ddns::{DdnsConfig, DdnsProvider, DdnsStatus, DdnsStore};
use sqlx::SqlitePool;

/// The setting and its status. The secret never leaves the server.
#[derive(Debug, Clone)]
pub struct SqliteDdnsStore {
    pool: SqlitePool,
}

impl SqliteDdnsStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[derive(sqlx::FromRow)]
struct Row {
    provider: String,
    hostname: String,
    secret: String,
    enabled: bool,
    ip: Option<String>,
    updated_at: Option<i64>,
    checked_at: Option<i64>,
    error: Option<String>,
}

#[async_trait]
impl DdnsStore for SqliteDdnsStore {
    async fn get(&self) -> Result<Option<(DdnsConfig, DdnsStatus)>, DomainError> {
        let row: Option<Row> = sqlx::query_as(
            "SELECT provider, hostname, secret, enabled, ip, updated_at, checked_at, error
             FROM ddns_settings WHERE id = 1",
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        let Some(r) = row else { return Ok(None) };
        let config = DdnsConfig {
            provider: DdnsProvider::parse(&r.provider)?,
            hostname: r.hostname,
            secret: r.secret,
            enabled: r.enabled,
        };
        let status = DdnsStatus {
            ip: r.ip.and_then(|ip| ip.parse().ok()),
            updated_at: r.updated_at,
            checked_at: r.checked_at,
            error: r.error,
        };
        Ok(Some((config, status)))
    }

    async fn save(&self, c: &DdnsConfig) -> Result<(), DomainError> {
        // Another provider or name starts over: the old status says nothing about it.
        sqlx::query(
            "INSERT INTO ddns_settings (id, provider, hostname, secret, enabled) VALUES (1, ?, ?, ?, ?)
             ON CONFLICT (id) DO UPDATE SET
               ip = CASE WHEN provider = excluded.provider AND hostname = excluded.hostname THEN ip END,
               updated_at = CASE WHEN provider = excluded.provider AND hostname = excluded.hostname THEN updated_at END,
               error = NULL,
               provider = excluded.provider, hostname = excluded.hostname,
               secret = excluded.secret, enabled = excluded.enabled",
        )
        .bind(c.provider.as_str())
        .bind(&c.hostname)
        .bind(&c.secret)
        .bind(c.enabled)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn clear(&self) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM ddns_settings")
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn record(&self, s: &DdnsStatus) -> Result<(), DomainError> {
        sqlx::query(
            "UPDATE ddns_settings SET ip = ?, updated_at = ?, checked_at = ?, error = ? WHERE id = 1",
        )
        .bind(s.ip.map(|ip| ip.to_string()))
        .bind(s.updated_at)
        .bind(s.checked_at)
        .bind(&s.error)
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
    async fn round_trip_and_a_new_name_starts_over() {
        let store = SqliteDdnsStore::new(db::memory().await.unwrap());
        assert!(store.get().await.unwrap().is_none());
        let c = DdnsConfig::new(DdnsProvider::DuckDns, "casa", "tok", true).unwrap();
        store.save(&c).await.unwrap();
        let s = DdnsStatus {
            ip: Some("203.0.113.7".parse().unwrap()),
            updated_at: Some(5),
            checked_at: Some(6),
            error: None,
        };
        store.record(&s).await.unwrap();
        store
            .save(&DdnsConfig {
                enabled: false,
                ..c.clone()
            })
            .await
            .unwrap();
        let (got, status) = store.get().await.unwrap().unwrap();
        assert_eq!(
            (got.enabled, got.secret.as_str(), status.ip),
            (false, "tok", s.ip)
        );
        store
            .save(&DdnsConfig::new(DdnsProvider::DuckDns, "outra", "tok", true).unwrap())
            .await
            .unwrap();
        assert_eq!(store.get().await.unwrap().unwrap().1.ip, None);
        store.clear().await.unwrap();
        assert!(store.get().await.unwrap().is_none());
    }
}
