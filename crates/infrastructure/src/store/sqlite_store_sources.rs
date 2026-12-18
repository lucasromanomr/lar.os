use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::store::{SourceId, SourceKind, SourceUrl, StoreSource, StoreSources};
use sqlx::SqlitePool;

/// Adapter: the store's sources in the `store_sources` table. The built-in
/// row has no address of its own; it takes `builtin_url` (`LAR_STORE_URL`).
#[derive(Debug, Clone)]
pub struct SqliteStoreSources {
    pool: SqlitePool,
    builtin_url: String,
}

impl SqliteStoreSources {
    pub fn new(pool: SqlitePool, builtin_url: impl Into<String>) -> Self {
        Self {
            pool,
            builtin_url: builtin_url.into(),
        }
    }

    fn source_of(&self, r: Row) -> Result<StoreSource, DomainError> {
        let stored = |e: DomainError| DomainError::external("stored store source", e);
        let builtin = r.builtin != 0;
        let url = if builtin { &self.builtin_url } else { &r.url };
        Ok(StoreSource {
            id: SourceId::parse(&r.id).map_err(stored)?,
            name: if builtin { "Community".into() } else { r.name },
            url: SourceUrl::parse(url).map_err(stored)?,
            kind: SourceKind::parse(&r.kind).map_err(stored)?,
            enabled: r.enabled != 0,
            builtin,
        })
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: String,
    name: String,
    url: String,
    kind: String,
    enabled: i64,
    builtin: i64,
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

fn not_found(id: &SourceId) -> DomainError {
    DomainError::NotFound(format!("store source {id}"))
}

#[async_trait]
impl StoreSources for SqliteStoreSources {
    async fn list(&self) -> Result<Vec<StoreSource>, DomainError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT id, name, url, kind, enabled, builtin FROM store_sources ORDER BY builtin DESC, added_at, id",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        rows.into_iter().map(|r| self.source_of(r)).collect()
    }

    async fn add(&self, source: &StoreSource) -> Result<(), DomainError> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
        sqlx::query("INSERT INTO store_sources (id, name, url, kind, enabled, builtin, added_at) VALUES (?, ?, ?, ?, ?, 0, ?)")
            .bind(source.id.as_str())
            .bind(&source.name)
            .bind(source.url.as_str())
            .bind(source.kind.as_str())
            .bind(i64::from(source.enabled))
            .bind(now)
            .execute(&self.pool)
            .await
            .map_err(|e| match &e {
                sqlx::Error::Database(d) if d.is_unique_violation() => {
                    DomainError::conflict("store_source_exists", "this store is already added")
                }
                _ => db(e),
            })?;
        Ok(())
    }

    async fn set_enabled(&self, id: &SourceId, enabled: bool) -> Result<(), DomainError> {
        let done = sqlx::query("UPDATE store_sources SET enabled = ? WHERE id = ?")
            .bind(i64::from(enabled))
            .bind(id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(not_found(id));
        }
        Ok(())
    }

    async fn remove(&self, id: &SourceId) -> Result<(), DomainError> {
        let done = sqlx::query("DELETE FROM store_sources WHERE id = ? AND builtin = 0")
            .bind(id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(not_found(id));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    const BUILTIN: &str = "https://example.com/casaos.zip";

    fn outside(id: &str) -> StoreSource {
        StoreSource {
            id: SourceId::parse(id).unwrap(),
            name: format!("{id} store"),
            url: SourceUrl::parse(&format!("https://{id}.example/s.zip")).unwrap(),
            kind: SourceKind::Casaos,
            enabled: true,
            builtin: false,
        }
    }

    async fn store() -> SqliteStoreSources {
        SqliteStoreSources::new(db::memory().await.unwrap(), BUILTIN)
    }

    #[tokio::test]
    async fn starts_with_the_builtin_source_at_the_configured_address() {
        let list = store().await.list().await.unwrap();
        assert_eq!(list.len(), 1);
        assert!(list[0].builtin && list[0].enabled);
        assert_eq!(list[0].name, "Community");
        assert_eq!(list[0].id.as_str(), "casaos");
        assert_eq!(list[0].url.as_str(), BUILTIN);
    }

    #[tokio::test]
    async fn adds_toggles_and_removes_outside_sources() {
        let s = store().await;
        s.add(&outside("bear")).await.unwrap();
        s.add(&outside("lsio")).await.unwrap();
        let mut again = outside("other");
        again.url = outside("bear").url;
        assert_eq!(
            s.add(&again).await.unwrap_err().code(),
            Some("store_source_exists")
        );

        s.set_enabled(&SourceId::parse("bear").unwrap(), false)
            .await
            .unwrap();
        s.set_enabled(&SourceId::parse("casaos").unwrap(), false)
            .await
            .unwrap();
        let list = s.list().await.unwrap();
        let got: Vec<(&str, bool)> = list.iter().map(|x| (x.id.as_str(), x.enabled)).collect();
        assert_eq!(got, [("casaos", false), ("bear", false), ("lsio", true)]);

        let casaos = SourceId::parse("casaos").unwrap();
        assert!(matches!(s.remove(&casaos).await, Err(DomainError::NotFound(_))));
        s.remove(&SourceId::parse("bear").unwrap()).await.unwrap();
        assert!(matches!(
            s.remove(&SourceId::parse("bear").unwrap()).await,
            Err(DomainError::NotFound(_))
        ));
        assert_eq!(s.list().await.unwrap().len(), 2);
    }
}
