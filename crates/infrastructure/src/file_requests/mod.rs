//! SQLite capabilities with atomic quota checks and an inbox per request.
mod inbox;
#[cfg(test)]
mod tests;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::file_requests::{FileRequest, Limits, MAX_FILES, RequestStore, missing};
use lar_domain::files::{ByteStream, FileName};
use lar_domain::share_links::ShareToken;
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};

/// A shared database and the canonical administrator Files root.
#[derive(Clone, Debug)]
pub struct SqliteFileRequests {
    db: SqlitePool,
    root: PathBuf,
}

impl SqliteFileRequests {
    /// The Files root must already exist.
    pub fn new(db: SqlitePool, root: &Path) -> Self {
        Self {
            db,
            root: root.to_owned(),
        }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    folder: String,
    identity: String,
    expires_at: i64,
    total: i64,
    per_file: i64,
    used: i64,
    received: i64,
}

impl TryFrom<Row> for FileRequest {
    type Error = DomainError;
    fn try_from(r: Row) -> Result<Self, Self::Error> {
        Ok(Self {
            id: r.id,
            folder: FileName::parse(&r.folder)?,
            identity: r.identity,
            expires_at: r.expires_at,
            total: r.total,
            per_file: r.per_file,
            used: r.used,
            received: r.received,
        })
    }
}

fn digest(token: &ShareToken) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

fn db_error(e: sqlx::Error) -> DomainError {
    DomainError::external("file requests", e)
}

#[async_trait]
impl RequestStore for SqliteFileRequests {
    async fn create(
        &self,
        token: &ShareToken,
        limits: Limits,
        expires: i64,
    ) -> Result<FileRequest, DomainError> {
        let (folder, identity) = inbox::create(&self.root).await?;
        let result = sqlx::query_as::<_, Row>(
            "INSERT INTO file_requests (token_hash,folder,identity,expires_at,total,per_file)
             VALUES (?,?,?,?,?,?) RETURNING *",
        )
        .bind(digest(token))
        .bind(&folder)
        .bind(identity)
        .bind(expires)
        .bind(limits.total)
        .bind(limits.per_file)
        .fetch_one(&self.db)
        .await;
        if result.is_err() {
            // Only remove a still-empty inbox.
            let _ = tokio::fs::remove_dir(self.root.join(folder)).await;
        }
        result.map_err(db_error)?.try_into()
    }

    async fn list(&self) -> Result<Vec<FileRequest>, DomainError> {
        sqlx::query_as::<_, Row>("SELECT * FROM file_requests ORDER BY id DESC")
            .fetch_all(&self.db)
            .await
            .map_err(db_error)?
            .into_iter()
            .map(TryInto::try_into)
            .collect()
    }

    async fn revoke(&self, id: i64) -> Result<(), DomainError> {
        let result = sqlx::query("DELETE FROM file_requests WHERE id=?")
            .bind(id)
            .execute(&self.db)
            .await
            .map_err(db_error)?;
        if result.rows_affected() == 0 {
            return Err(missing());
        }
        Ok(())
    }

    async fn find(&self, token: &ShareToken) -> Result<FileRequest, DomainError> {
        sqlx::query_as::<_, Row>("SELECT * FROM file_requests WHERE token_hash=?")
            .bind(digest(token))
            .fetch_optional(&self.db)
            .await
            .map_err(db_error)?
            .ok_or_else(missing)?
            .try_into()
    }

    async fn deliver(
        &self,
        request: &FileRequest,
        name: FileName,
        size: i64,
        body: ByteStream,
    ) -> Result<(), DomainError> {
        let file = tokio::time::timeout(
            std::time::Duration::from_secs(900),
            inbox::stage(&self.root, request, size, body),
        )
        .await
        .map_err(|_| DomainError::invalid("file_request_timeout", "transfer timed out"))??;
        // This update is the commit point. No database lock is held while clients send data.
        let result = sqlx::query(
            "UPDATE file_requests SET used=used+?, received=received+1
             WHERE id=? AND expires_at>unixepoch() AND used+?<=total
              AND ? BETWEEN 1 AND per_file AND received<?",
        )
        .bind(size)
        .bind(request.id)
        .bind(size)
        .bind(size)
        .bind(MAX_FILES)
        .execute(&self.db)
        .await
        .map_err(db_error)?;
        if result.rows_affected() == 0 {
            return Err(missing());
        }
        if let Err(e) = file.publish(name).await {
            sqlx::query("UPDATE file_requests SET used=used-?, received=received-1 WHERE id=?")
                .bind(size)
                .bind(request.id)
                .execute(&self.db)
                .await
                .map_err(db_error)?;
            return Err(e);
        }
        Ok(())
    }
}
