//! SQLite adapter for the Files sidebar: `files_sidebar` (one row holding a JSON list)
//! for administrators, `files_member_sidebar` (one row per member) for members.

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{RelativePath, SidebarPlaces, SidebarStore};
use sqlx::SqlitePool;

/// The pinned folders in `files_sidebar`.
#[derive(Debug, Clone)]
pub struct SqliteSidebarStore {
    pool: SqlitePool,
    /// The member whose sidebar this is; `None` for the administrators' shared one.
    member: Option<i64>,
}

impl SqliteSidebarStore {
    /// The administrators' sidebar.
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool, member: None }
    }

    /// The sidebar of the member `user_id`.
    pub fn for_member(pool: SqlitePool, user_id: i64) -> Self {
        Self {
            pool,
            member: Some(user_id),
        }
    }

    async fn raw(&self) -> Result<Option<String>, sqlx::Error> {
        match self.member {
            None => {
                sqlx::query_scalar("SELECT places FROM files_sidebar WHERE id = 1")
                    .fetch_optional(&self.pool)
                    .await
            }
            Some(user) => {
                sqlx::query_scalar("SELECT places FROM files_member_sidebar WHERE user_id = ?")
                    .bind(user)
                    .fetch_optional(&self.pool)
                    .await
            }
        }
    }

    async fn write(&self, raw: String) -> Result<(), sqlx::Error> {
        let query = match self.member {
            None => sqlx::query(
                "INSERT INTO files_sidebar (id, places) VALUES (1, ?)
                 ON CONFLICT (id) DO UPDATE SET places = excluded.places, updated_at = unixepoch()",
            )
            .bind(raw),
            Some(user) => sqlx::query(
                "INSERT INTO files_member_sidebar (places, user_id) VALUES (?, ?)
                 ON CONFLICT (user_id) DO UPDATE SET places = excluded.places, updated_at = unixepoch()",
            )
            .bind(raw)
            .bind(user),
        };
        query.execute(&self.pool).await.map(drop)
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl SidebarStore for SqliteSidebarStore {
    async fn load(&self) -> Result<Option<SidebarPlaces>, DomainError> {
        let Some(raw) = self.raw().await.map_err(db)? else {
            return Ok(None);
        };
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
        self.write(raw).await.map_err(db)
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

    #[tokio::test]
    async fn each_member_keeps_a_sidebar_of_their_own() {
        let pool = db::memory().await.unwrap();
        for (id, name) in [(1, "admin"), (2, "ana")] {
            sqlx::query("INSERT INTO auth_users (id, username, password_hash) VALUES (?, ?, 'x')")
                .bind(id)
                .bind(name)
                .execute(&pool)
                .await
                .unwrap();
        }
        let admin = SqliteSidebarStore::new(pool.clone());
        let ana = SqliteSidebarStore::for_member(pool.clone(), 2);
        let places = SidebarPlaces::new(vec![RelativePath::parse("Fotos").unwrap()]).unwrap();
        ana.save(&places).await.unwrap();
        ana.save(&places).await.unwrap();
        assert_eq!(ana.load().await.unwrap(), Some(places));
        assert_eq!(admin.load().await.unwrap(), None);
        assert_eq!(
            SqliteSidebarStore::for_member(pool, 1).load().await.unwrap(),
            None
        );
    }
}
