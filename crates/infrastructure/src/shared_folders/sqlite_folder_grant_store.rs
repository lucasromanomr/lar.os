//! `shared_folders_grants`: one row per member and shared folder.

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::RelativePath;
use lar_domain::shared_folders::{FolderGrant, FolderGrantStore, NewFolderGrant};
use sqlx::SqlitePool;

/// Grants kept in `shared_folders_grants`.
#[derive(Debug, Clone)]
pub struct SqliteFolderGrantStore {
    pool: SqlitePool,
}

impl SqliteFolderGrantStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    path: String,
    writable: bool,
}

impl TryFrom<Row> for FolderGrant {
    type Error = DomainError;

    fn try_from(row: Row) -> Result<Self, DomainError> {
        Ok(Self {
            id: row.id,
            path: RelativePath::parse(&row.path)?,
            writable: row.writable,
        })
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl FolderGrantStore for SqliteFolderGrantStore {
    async fn list(&self, user_id: i64) -> Result<Vec<FolderGrant>, DomainError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT id, path, writable FROM shared_folders_grants WHERE user_id = ? ORDER BY path",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        rows.into_iter().map(TryInto::try_into).collect()
    }

    async fn find(&self, user_id: i64, id: i64) -> Result<Option<FolderGrant>, DomainError> {
        let row: Option<Row> = sqlx::query_as(
            "SELECT id, path, writable FROM shared_folders_grants WHERE user_id = ? AND id = ?",
        )
        .bind(user_id)
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        row.map(TryInto::try_into).transpose()
    }

    async fn replace(&self, user_id: i64, grants: &[NewFolderGrant]) -> Result<(), DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM auth_users WHERE id = ?")
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
        if exists.is_none() {
            return Err(DomainError::NotFound(format!("user {user_id}")));
        }
        // Folders kept keep their id, so a member's open Files window keeps working.
        let paths: Vec<&str> = grants.iter().map(|g| g.path.as_str()).collect();
        let keep = serde_json::to_string(&paths).map_err(|e| DomainError::external("json", e))?;
        sqlx::query(
            "DELETE FROM shared_folders_grants WHERE user_id = ? AND path NOT IN (SELECT value FROM json_each(?))",
        )
        .bind(user_id)
        .bind(keep)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        for grant in grants {
            sqlx::query(
                "INSERT INTO shared_folders_grants (user_id, path, writable) VALUES (?, ?, ?)
                 ON CONFLICT (user_id, path) DO UPDATE SET writable = excluded.writable",
            )
            .bind(user_id)
            .bind(grant.path.as_str())
            .bind(grant.writable)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }
        tx.commit().await.map_err(db)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn grant(path: &str, writable: bool) -> NewFolderGrant {
        NewFolderGrant {
            path: RelativePath::parse(path).unwrap(),
            writable,
        }
    }

    #[tokio::test]
    async fn replaces_keeping_ids_of_kept_folders() {
        let pool = db::memory().await.unwrap();
        sqlx::query("INSERT INTO auth_users (id, username, password_hash) VALUES (2, 'ana', 'x')")
            .execute(&pool)
            .await
            .unwrap();
        let store = SqliteFolderGrantStore::new(pool);
        store
            .replace(2, &[grant("Media", false), grant("Docs", true)])
            .await
            .unwrap();
        let media = store
            .list(2)
            .await
            .unwrap()
            .into_iter()
            .find(|g| g.name() == "Media")
            .unwrap();
        store.replace(2, &[grant("Media", true)]).await.unwrap();
        let after = store.list(2).await.unwrap();
        assert_eq!(after.len(), 1);
        assert_eq!(after[0].id, media.id);
        assert!(after[0].writable);
        assert_eq!(
            store.find(2, media.id).await.unwrap().map(|g| g.id),
            Some(media.id)
        );
        assert_eq!(store.find(3, media.id).await.unwrap(), None);
        assert!(matches!(
            store.replace(9, &[]).await,
            Err(DomainError::NotFound(_))
        ));
    }
}
