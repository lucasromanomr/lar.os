//! SQLite adapter for the file index (`files_index_*`, FTS5 trigram names; see the migration).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::{
    FileIndexStore, IndexSettings, RelativePath, ScannedFolder, SearchQuery, SearchResult, fold,
};
use sqlx::{Sqlite, SqlitePool, Transaction};

use super::search::search;

/// The index in the LarOS database.
#[derive(Debug, Clone)]
pub struct SqliteFileIndex {
    pool: SqlitePool,
}

impl SqliteFileIndex {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

pub(super) fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("file index", e)
}

fn seconds(at: SystemTime) -> i64 {
    at.duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

fn moment(secs: Option<i64>) -> Option<SystemTime> {
    secs.and_then(|s| u64::try_from(s).ok())
        .map(|s| UNIX_EPOCH + Duration::from_secs(s))
}

/// The `[from, to)` range of paths strictly below `dir` (`None` for the root: everything).
/// `0` sorts right after `/`, so `dir/` up to `dir0` holds exactly its descendants.
pub(super) fn below(dir: &RelativePath) -> Option<(String, String)> {
    (!dir.is_root()).then(|| (format!("{dir}/"), format!("{dir}0")))
}

/// Deletes `dir`'s descendants and its folder row (items and folders).
async fn forget_tree(tx: &mut Transaction<'_, Sqlite>, dir: &RelativePath) -> Result<(), DomainError> {
    let Some((from, to)) = below(dir) else {
        sqlx::query("DELETE FROM files_index_items")
            .execute(&mut **tx)
            .await
            .map_err(db)?;
        sqlx::query("DELETE FROM files_index_folders")
            .execute(&mut **tx)
            .await
            .map_err(db)?;
        return Ok(());
    };
    for sql in [
        "DELETE FROM files_index_items WHERE path >= ?1 AND path < ?2",
        "DELETE FROM files_index_folders WHERE (path >= ?1 AND path < ?2) OR path = ?3",
    ] {
        sqlx::query(sql)
            .bind(&from)
            .bind(&to)
            .bind(dir.as_str())
            .execute(&mut **tx)
            .await
            .map_err(db)?;
    }
    Ok(())
}

#[async_trait]
impl FileIndexStore for SqliteFileIndex {
    async fn settings(&self) -> Result<IndexSettings, DomainError> {
        let (enabled, ready, last, full): (bool, bool, Option<i64>, Option<i64>) = sqlx::query_as(
            "SELECT enabled, ready, last_pass, last_full_pass FROM files_index_settings WHERE id = 1",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db)?;
        Ok(IndexSettings {
            enabled,
            ready,
            last_pass: moment(last),
            last_full_pass: moment(full),
        })
    }

    async fn set_enabled(&self, enabled: bool) -> Result<(), DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        if !enabled {
            forget_tree(&mut tx, &RelativePath::root()).await?;
            sqlx::query("UPDATE files_index_settings SET ready = 0, last_pass = NULL, last_full_pass = NULL WHERE id = 1")
                .execute(&mut *tx)
                .await
                .map_err(db)?;
        }
        sqlx::query("UPDATE files_index_settings SET enabled = ? WHERE id = 1")
            .bind(enabled)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        tx.commit().await.map_err(db)
    }

    async fn folder_stamp(&self, dir: &RelativePath) -> Result<Option<i64>, DomainError> {
        sqlx::query_scalar("SELECT stamp FROM files_index_folders WHERE path = ?")
            .bind(dir.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(db)
    }

    async fn child_folders(&self, dir: &RelativePath) -> Result<Vec<RelativePath>, DomainError> {
        let paths: Vec<String> = sqlx::query_scalar(
            "SELECT path FROM files_index_items WHERE parent = ? AND kind = 'dir' ORDER BY folded",
        )
        .bind(dir.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        paths.iter().map(|p| RelativePath::parse(p)).collect()
    }

    async fn replace_folder(&self, dir: &RelativePath, folder: &ScannedFolder) -> Result<(), DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        let old: Vec<(String, String)> =
            sqlx::query_as("SELECT path, kind FROM files_index_items WHERE parent = ?")
                .bind(dir.as_str())
                .fetch_all(&mut *tx)
                .await
                .map_err(db)?;
        for (path, kind) in &old {
            let kept = folder.entries.iter().find(|e| e.path.as_str() == path);
            if kind == "dir" && kept.is_none_or(|e| e.kind.as_str() != "dir") {
                forget_tree(&mut tx, &RelativePath::parse(path)?).await?;
            }
            if kept.is_none() {
                sqlx::query("DELETE FROM files_index_items WHERE path = ?")
                    .bind(path)
                    .execute(&mut *tx)
                    .await
                    .map_err(db)?;
            }
        }
        for entry in &folder.entries {
            let path = entry.path.as_str();
            sqlx::query(
                "INSERT INTO files_index_items (path, parent, name, folded, depth, kind, size_bytes, modified)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT (path) DO UPDATE SET kind = excluded.kind, size_bytes = excluded.size_bytes,
                     modified = excluded.modified
                 WHERE kind != excluded.kind OR size_bytes != excluded.size_bytes OR modified != excluded.modified",
            )
            .bind(path)
            .bind(dir.as_str())
            .bind(&entry.name)
            .bind(fold(&entry.name))
            .bind(i64::try_from(path.matches('/').count()).unwrap_or(i64::MAX))
            .bind(entry.kind.as_str())
            .bind(i64::try_from(entry.size_bytes).unwrap_or(i64::MAX))
            .bind(seconds(entry.modified))
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }
        sqlx::query("INSERT INTO files_index_folders (path, stamp) VALUES (?, ?) ON CONFLICT (path) DO UPDATE SET stamp = excluded.stamp")
            .bind(dir.as_str())
            .bind(folder.stamp)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        tx.commit().await.map_err(db)
    }

    async fn remove_folder(&self, dir: &RelativePath) -> Result<(), DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        forget_tree(&mut tx, dir).await?;
        tx.commit().await.map_err(db)
    }

    async fn finish_pass(&self, at: SystemTime, full: bool) -> Result<(), DomainError> {
        sqlx::query(
            "UPDATE files_index_settings SET ready = 1, last_pass = ?1,
                 last_full_pass = CASE WHEN ?2 THEN ?1 ELSE last_full_pass END
             WHERE id = 1 AND enabled = 1",
        )
        .bind(seconds(at))
        .bind(full)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn count(&self) -> Result<u64, DomainError> {
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM files_index_items")
            .fetch_one(&self.pool)
            .await
            .map_err(db)?;
        Ok(u64::try_from(n).unwrap_or(0))
    }

    async fn search(&self, query: &SearchQuery) -> Result<SearchResult, DomainError> {
        search(&self.pool, query).await
    }
}
