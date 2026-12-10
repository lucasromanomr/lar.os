//! SQLite adapter for exposures (`tailscale_exposures`).

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::gateway::RouteId;
use lar_domain::tailscale::{Exposure, ExposureMode, ExposurePort, ExposureStore};
use sqlx::SqlitePool;

/// Exposures in `tailscale_exposures`.
#[derive(Debug, Clone)]
pub struct SqliteExposureStore {
    pool: SqlitePool,
}

impl SqliteExposureStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    route_id: i64,
    mode: String,
    port: i64,
    internal_port: i64,
}

impl Row {
    fn into_exposure(self) -> Result<Exposure, DomainError> {
        let bad = || DomainError::external("tailscale_exposures", "corrupt row");
        let mode = match self.mode.as_str() {
            "tailnet" => ExposureMode::Tailnet,
            "funnel" => ExposureMode::Funnel,
            _ => return Err(bad()),
        };
        let port = u16::try_from(self.port).map_err(|_| bad())?;
        Ok(Exposure {
            id: self.id,
            route_id: self.route_id,
            mode,
            port: ExposurePort::new(port, mode)?,
            internal_port: u16::try_from(self.internal_port).map_err(|_| bad())?,
        })
    }
}

fn mode_str(mode: ExposureMode) -> &'static str {
    match mode {
        ExposureMode::Tailnet => "tailnet",
        ExposureMode::Funnel => "funnel",
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl ExposureStore for SqliteExposureStore {
    async fn list(&self) -> Result<Vec<Exposure>, DomainError> {
        sqlx::query_as::<_, Row>(
            "SELECT id, route_id, mode, port, internal_port FROM tailscale_exposures ORDER BY port",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db)?
        .into_iter()
        .map(Row::into_exposure)
        .collect()
    }

    async fn insert(
        &self,
        route_id: RouteId,
        mode: ExposureMode,
        port: ExposurePort,
        internal_port: u16,
    ) -> Result<Exposure, DomainError> {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO tailscale_exposures (route_id, mode, port, internal_port) VALUES (?, ?, ?, ?)
             ON CONFLICT (port) DO NOTHING RETURNING id",
        )
        .bind(route_id)
        .bind(mode_str(mode))
        .bind(port.get())
        .bind(internal_port)
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?
        .ok_or_else(|| DomainError::Conflict("that port already publishes an app".into()))?;
        Ok(Exposure {
            id,
            route_id,
            mode,
            port,
            internal_port,
        })
    }

    async fn set_internal_port(&self, id: i64, internal_port: u16) -> Result<(), DomainError> {
        sqlx::query("UPDATE tailscale_exposures SET internal_port = ? WHERE id = ?")
            .bind(internal_port)
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn delete(&self, id: i64) -> Result<(), DomainError> {
        let done = sqlx::query("DELETE FROM tailscale_exposures WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(DomainError::NotFound("exposure".into()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[tokio::test]
    async fn round_trip() {
        let store = SqliteExposureStore::new(db::memory().await.unwrap());
        let port = ExposurePort::new(10000, ExposureMode::Funnel).unwrap();
        let e = store.insert(7, ExposureMode::Funnel, port, 41_001).await.unwrap();
        assert!(matches!(
            store.insert(8, ExposureMode::Funnel, port, 41_002).await,
            Err(DomainError::Conflict(_))
        ));
        store.set_internal_port(e.id, 41_003).await.unwrap();
        let all = store.list().await.unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(
            (all[0].route_id, all[0].mode, all[0].internal_port),
            (7, ExposureMode::Funnel, 41_003)
        );
        store.delete(e.id).await.unwrap();
        assert!(matches!(store.delete(e.id).await, Err(DomainError::NotFound(_))));
    }
}
