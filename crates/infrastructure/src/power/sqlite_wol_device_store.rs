use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::power::{DeviceName, MacAddress, NewWolDevice, WolDevice, WolDeviceStore};
use sqlx::SqlitePool;

/// Wake-on-LAN devices in the `power_wol_devices` table.
#[derive(Debug, Clone)]
pub struct SqliteWolDeviceStore {
    pool: SqlitePool,
}

impl SqliteWolDeviceStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    name: String,
    mac: String,
    created_at: i64,
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

impl TryFrom<Row> for WolDevice {
    type Error = DomainError;

    fn try_from(r: Row) -> Result<Self, DomainError> {
        let stored = |e: DomainError| DomainError::external("stored wake-on-lan device", e);
        Ok(Self {
            id: r.id,
            name: DeviceName::parse(&r.name).map_err(stored)?,
            mac: MacAddress::parse(&r.mac).map_err(stored)?,
            created_at: SystemTime::UNIX_EPOCH
                + Duration::from_secs(u64::try_from(r.created_at).unwrap_or(0)),
        })
    }
}

#[async_trait]
impl WolDeviceStore for SqliteWolDeviceStore {
    async fn list(&self) -> Result<Vec<WolDevice>, DomainError> {
        let rows: Vec<Row> =
            sqlx::query_as("SELECT id, name, mac, created_at FROM power_wol_devices ORDER BY id")
                .fetch_all(&self.pool)
                .await
                .map_err(db)?;
        rows.into_iter().map(WolDevice::try_from).collect()
    }

    async fn add(&self, device: &NewWolDevice) -> Result<WolDevice, DomainError> {
        let row: Row = sqlx::query_as(
            "INSERT INTO power_wol_devices (name, mac, created_at) VALUES (?, ?, unixepoch())
             RETURNING id, name, mac, created_at",
        )
        .bind(device.name.as_str())
        .bind(device.mac.to_string())
        .fetch_one(&self.pool)
        .await
        .map_err(|e| match &e {
            // The UNIQUE index decides, so two racing adds of one MAC cannot both win.
            sqlx::Error::Database(d) if d.is_unique_violation() => {
                DomainError::Conflict(format!("{} is already saved", device.mac))
            }
            _ => db(e),
        })?;
        row.try_into()
    }

    async fn get(&self, id: i64) -> Result<WolDevice, DomainError> {
        let row: Option<Row> =
            sqlx::query_as("SELECT id, name, mac, created_at FROM power_wol_devices WHERE id = ?")
                .bind(id)
                .fetch_optional(&self.pool)
                .await
                .map_err(db)?;
        row.ok_or_else(|| DomainError::NotFound(format!("device {id}")))?
            .try_into()
    }

    async fn remove(&self, id: i64) -> Result<(), DomainError> {
        let done = sqlx::query("DELETE FROM power_wol_devices WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(DomainError::NotFound(format!("device {id}")));
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::db;

    fn device(name: &str, mac: &str) -> NewWolDevice {
        NewWolDevice {
            name: DeviceName::parse(name).unwrap(),
            mac: MacAddress::parse(mac).unwrap(),
        }
    }

    #[tokio::test]
    async fn adds_lists_gets_and_removes() {
        let store = SqliteWolDeviceStore::new(db::memory().await.unwrap());
        let a = store.add(&device("Desktop", "aa:bb:cc:00:11:22")).await.unwrap();
        let b = store.add(&device("NAS", "02-00-00-00-00-01")).await.unwrap();
        assert_eq!(a.mac.to_string(), "AA:BB:CC:00:11:22");
        let all = store.list().await.unwrap();
        assert_eq!(
            all.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(),
            ["Desktop", "NAS"]
        );
        assert_eq!(store.get(b.id).await.unwrap(), b);
        store.remove(a.id).await.unwrap();
        assert!(matches!(store.get(a.id).await, Err(DomainError::NotFound(_))));
        assert!(matches!(store.remove(a.id).await, Err(DomainError::NotFound(_))));
    }

    #[tokio::test]
    async fn the_same_mac_is_a_conflict_whatever_the_spelling() {
        let store = SqliteWolDeviceStore::new(db::memory().await.unwrap());
        store.add(&device("One", "aa:bb:cc:00:11:22")).await.unwrap();
        let e = store.add(&device("Two", "AABBCC001122")).await.unwrap_err();
        assert!(matches!(e, DomainError::Conflict(_)), "{e:?}");
    }
}
