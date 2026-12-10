//! SQLite adapter for the Files sidebar (`files_sidebar`, one row holding a JSON list).

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{RelativePath, SidebarPlaces, SidebarStore};
use sqlx::SqlitePool;

/// The pinned folders in `files_sidebar`.
#[derive(Debug, Clone)]
pub struct SqliteSidebarStore {
    pool: SqlitePool,
}

impl SqliteSidebarStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl SidebarStore for SqliteSidebarStore {
    async fn load(&self) -> Result<Option<SidebarPlaces>, DomainError> {
        let raw: Option<String> = sqlx::query_scalar("SELECT places FROM files_sidebar WHERE id = 1")
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?;
        let Some(raw) = raw else { return Ok(None) };
        let paths: Vec<String> =
            serde_json::from_str(&raw).map_err(|e| DomainError::external("files sidebar", e))?;
        let places = paths
            .iter()
            .map(|p| RelativePath::parse(p))
            .collect::<Result<_, _>>()?;
        SidebarPlaces::new(places).map(Some)
    }

    async fn save(&self, places: &SidebarPlaces) -> Result<(), DomainError> {
        let paths: Vec<&str> = places.as_slice().iter().map(RelativePath::as_str).collect();
        let raw = serde_json::to_string(&paths).map_err(|e| DomainError::external("files sidebar", e))?;
        sqlx::query(
            "INSERT INTO files_sidebar (id, places) VALUES (1, ?)
             ON CONFLICT (id) DO UPDATE SET places = excluded.places, updated_at = unixepoch()",
        )
        .bind(raw)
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
    async fn round_trip_keeps_order_and_empty_lists() {
        let store = SqliteSidebarStore::new(db::memory().await.unwrap());
        assert_eq!(store.load().await.unwrap(), None);
        let places = ["Media/Photos", "", "Docs"].map(|p| RelativePath::parse(p).unwrap());
        let places = SidebarPlaces::new(places.to_vec()).unwrap();
        store.save(&places).await.unwrap();
        assert_eq!(store.load().await.unwrap(), Some(places));
        let empty = SidebarPlaces::new(Vec::new()).unwrap();
        store.save(&empty).await.unwrap();
        assert_eq!(store.load().await.unwrap(), Some(empty));
    }
}
