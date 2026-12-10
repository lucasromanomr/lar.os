use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::RelativePath;
use lar_domain::share_links::{
    PasswordHash, ShareLink, ShareLinkDraft, ShareLinkId, ShareLinkRepository, ShareToken,
};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;

/// Links in `share_links_links`, grants in `share_links_grants`, both keyed
/// by the SHA-256 of their token so the database never holds a usable secret.
#[derive(Debug, Clone)]
pub struct SqliteShareLinkRepository {
    pool: SqlitePool,
}

impl SqliteShareLinkRepository {
    /// Uses the shared LarOS database.
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    path: String,
    is_folder: bool,
    password_hash: Option<String>,
    created_at: i64,
    expires_at: Option<i64>,
    max_downloads: Option<i64>,
    downloads: i64,
}

/// The columns of [`Row`], as a literal so queries stay static strings.
macro_rules! columns {
    () => {
        "id, path, is_folder, password_hash, created_at, expires_at, max_downloads, downloads"
    };
}

impl TryFrom<Row> for ShareLink {
    type Error = DomainError;

    fn try_from(r: Row) -> Result<Self, DomainError> {
        let count = |n: i64| u32::try_from(n).map_err(|e| DomainError::external("stored share link", e));
        Ok(Self {
            id: r.id,
            path: RelativePath::parse(&r.path).map_err(|e| DomainError::external("stored share link", e))?,
            is_folder: r.is_folder,
            created_at: time_of(r.created_at),
            expires_at: r.expires_at.map(time_of),
            password: r.password_hash.map(PasswordHash),
            max_downloads: r.max_downloads.map(count).transpose()?,
            downloads: count(r.downloads)?,
        })
    }
}

fn hash(token: &ShareToken) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// Unix seconds; times before 1970 read as 0.
fn unix(t: SystemTime) -> i64 {
    let secs = t.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_secs();
    i64::try_from(secs).unwrap_or(i64::MAX)
}

fn time_of(secs: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(u64::try_from(secs).unwrap_or(0))
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl ShareLinkRepository for SqliteShareLinkRepository {
    async fn create(&self, token: &ShareToken, d: &ShareLinkDraft) -> Result<ShareLink, DomainError> {
        let row: Row = sqlx::query_as(concat!(
            "INSERT INTO share_links_links
                 (token_hash, path, is_folder, password_hash, created_at, expires_at, max_downloads)
             VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING ",
            columns!()
        ))
        .bind(hash(token))
        .bind(d.path.as_str())
        .bind(d.is_folder)
        .bind(d.password.as_ref().map(|p| p.0.as_str()))
        .bind(unix(d.created_at))
        .bind(d.expires_at.map(unix))
        .bind(d.max_downloads.map(i64::from))
        .fetch_one(&self.pool)
        .await
        .map_err(db)?;
        row.try_into()
    }

    async fn list(&self) -> Result<Vec<ShareLink>, DomainError> {
        let rows: Vec<Row> = sqlx::query_as(concat!(
            "SELECT ",
            columns!(),
            " FROM share_links_links ORDER BY id DESC"
        ))
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        rows.into_iter().map(TryInto::try_into).collect()
    }

    async fn delete(&self, id: ShareLinkId) -> Result<(), DomainError> {
        let done = sqlx::query("DELETE FROM share_links_links WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(DomainError::NotFound("share link".into()));
        }
        Ok(())
    }

    async fn find_by_token(&self, token: &ShareToken) -> Result<Option<ShareLink>, DomainError> {
        let row: Option<Row> = sqlx::query_as(concat!(
            "SELECT ",
            columns!(),
            " FROM share_links_links WHERE token_hash = ?"
        ))
        .bind(hash(token))
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        row.map(TryInto::try_into).transpose()
    }

    async fn count_download(&self, id: ShareLinkId, now: SystemTime) -> Result<bool, DomainError> {
        // One statement: the check and the increment cannot be split by another download.
        let counted: Option<i64> = sqlx::query_scalar(
            "UPDATE share_links_links SET downloads = downloads + 1
             WHERE id = ?
               AND (max_downloads IS NULL OR downloads < max_downloads)
               AND (expires_at IS NULL OR expires_at > ?)
             RETURNING downloads",
        )
        .bind(id)
        .bind(unix(now))
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        Ok(counted.is_some())
    }

    async fn add_grant(
        &self,
        id: ShareLinkId,
        grant: &ShareToken,
        now: SystemTime,
        expires_at: SystemTime,
    ) -> Result<(), DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        sqlx::query("DELETE FROM share_links_grants WHERE expires_at <= ?")
            .bind(unix(now))
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        sqlx::query("INSERT INTO share_links_grants (token_hash, link_id, expires_at) VALUES (?, ?, ?)")
            .bind(hash(grant))
            .bind(id)
            .bind(unix(expires_at))
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        tx.commit().await.map_err(db)
    }

    async fn has_grant(
        &self,
        id: ShareLinkId,
        grant: &ShareToken,
        now: SystemTime,
    ) -> Result<bool, DomainError> {
        let found: Option<i64> = sqlx::query_scalar(
            "SELECT 1 FROM share_links_grants WHERE token_hash = ? AND link_id = ? AND expires_at > ?",
        )
        .bind(hash(grant))
        .bind(id)
        .bind(unix(now))
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        Ok(found.is_some())
    }
}

#[cfg(test)]
mod tests;
