//! SQLite adapter for the kept Tailscale options and key (`tailscale_settings`, one row).

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::tailscale::{AuthKey, DeviceName, TailscaleSettingsStore, UpOptions};
use sqlx::SqlitePool;

/// The kept options in `tailscale_settings`. Like every secret, the key stays
/// in the database (only root reads it) and never goes to logs or responses.
#[derive(Debug, Clone)]
pub struct SqliteTailscaleSettingsStore {
    pool: SqlitePool,
}

impl SqliteTailscaleSettingsStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    auth_key: Option<String>,
    hostname: Option<String>,
    ssh: bool,
    exit_node: bool,
    advertise_lan: bool,
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl TailscaleSettingsStore for SqliteTailscaleSettingsStore {
    async fn load(&self) -> Result<Option<UpOptions>, DomainError> {
        let row: Option<Row> = sqlx::query_as(
            "SELECT auth_key, hostname, ssh, exit_node, advertise_lan FROM tailscale_settings WHERE id = 1",
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        row.map(|r| {
            Ok(UpOptions {
                auth_key: r.auth_key.as_deref().map(AuthKey::parse).transpose()?,
                hostname: r.hostname.as_deref().map(DeviceName::parse).transpose()?,
                ssh: r.ssh,
                exit_node: r.exit_node,
                advertise_lan: r.advertise_lan,
            })
        })
        .transpose()
    }

    async fn save(&self, options: &UpOptions) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT INTO tailscale_settings (id, auth_key, hostname, ssh, exit_node, advertise_lan)
             VALUES (1, ?, ?, ?, ?, ?)
             ON CONFLICT (id) DO UPDATE SET auth_key = excluded.auth_key, hostname = excluded.hostname,
               ssh = excluded.ssh, exit_node = excluded.exit_node,
               advertise_lan = excluded.advertise_lan, updated_at = unixepoch()",
        )
        .bind(options.auth_key.as_ref().map(AuthKey::expose))
        .bind(options.hostname.as_ref().map(DeviceName::as_str))
        .bind(options.ssh)
        .bind(options.exit_node)
        .bind(options.advertise_lan)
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

    #[tokio::test]
    async fn round_trip_and_forget() {
        let store = SqliteTailscaleSettingsStore::new(db::memory().await.unwrap());
        assert!(store.load().await.unwrap().is_none());
        let mut options = UpOptions {
            auth_key: Some(AuthKey::parse("tskey-auth-k123-ABCdef456").unwrap()),
            hostname: Some(DeviceName::parse("lar-pi").unwrap()),
            ssh: true,
            exit_node: false,
            advertise_lan: true,
        };
        store.save(&options).await.unwrap();
        assert_eq!(store.load().await.unwrap(), Some(options.clone()));
        options.auth_key = None;
        options.hostname = None;
        store.save(&options).await.unwrap();
        assert_eq!(store.load().await.unwrap(), Some(options));
    }
}
