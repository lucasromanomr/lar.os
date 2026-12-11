use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::approvals::{
    APPROVAL_WINDOW, Approval, ApprovalStatus, ApprovalStore, HeldAction, UseOutcome,
};
use sqlx::SqlitePool;

use crate::auth::sqlite_session_store::unix;

/// Requests in the `approvals_requests` table.
#[derive(Debug, Clone)]
pub struct SqliteApprovalStore {
    pool: SqlitePool,
}

impl SqliteApprovalStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

macro_rules! columns {
    () => {
        "id, user_id, token_id, token_name, method, path, body, digest, status, created_at, decided_at"
    };
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    user_id: i64,
    token_id: i64,
    token_name: String,
    method: String,
    path: String,
    body: Option<String>,
    digest: Vec<u8>,
    status: String,
    created_at: i64,
    decided_at: Option<i64>,
}

impl From<Row> for Approval {
    fn from(row: Row) -> Self {
        let digest: [u8; 32] = row.digest.try_into().unwrap_or([0; 32]);
        Self {
            id: row.id,
            user_id: row.user_id,
            token_id: row.token_id,
            token_name: row.token_name,
            action: HeldAction::stored(row.method, row.path, row.body, digest),
            status: ApprovalStatus::parse(&row.status),
            created_at: time(row.created_at),
            decided_at: row.decided_at.map(time),
        }
    }
}

fn time(secs: i64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(u64::try_from(secs).unwrap_or(0))
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

/// Unix time before which a pending request or an unused approval is too old.
fn cutoff(now: SystemTime) -> i64 {
    unix(now) - i64::try_from(APPROVAL_WINDOW.as_secs()).unwrap_or(i64::MAX)
}

#[async_trait]
impl ApprovalStore for SqliteApprovalStore {
    async fn hold(
        &self,
        user_id: i64,
        token_id: i64,
        action: &HeldAction,
        now: SystemTime,
    ) -> Result<(Approval, bool), DomainError> {
        let digest = action.digest();
        let mut tx = self.pool.begin().await.map_err(db)?;
        let open: Option<Row> = sqlx::query_as(concat!(
            "SELECT ",
            columns!(),
            " FROM approvals_requests
              WHERE token_id = ? AND digest = ? AND status = 'pending' AND created_at > ?
              ORDER BY id DESC LIMIT 1"
        ))
        .bind(token_id)
        .bind(digest.as_slice())
        .bind(cutoff(now))
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        if let Some(open) = open {
            return Ok((open.into(), false));
        }
        let row: Option<Row> = sqlx::query_as(concat!(
            "INSERT INTO approvals_requests (user_id, token_id, token_name, method, path, body, digest, created_at)
             SELECT ?1, id, name, ?3, ?4, ?5, ?6, ?7 FROM api_tokens WHERE id = ?2 AND user_id = ?1
             RETURNING ",
            columns!()
        ))
        .bind(user_id)
        .bind(token_id)
        .bind(&action.method)
        .bind(&action.path)
        .bind(action.body.as_deref())
        .bind(digest.as_slice())
        .bind(unix(now))
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        let row = row.ok_or_else(|| DomainError::NotFound("API token".into()))?;
        Ok((row.into(), true))
    }

    async fn use_approval(
        &self,
        id: i64,
        token_id: i64,
        action: &HeldAction,
        now: SystemTime,
    ) -> Result<UseOutcome, DomainError> {
        let digest = action.digest();
        // Spending is one statement, so two requests cannot both use one approval.
        let spent = sqlx::query(
            "UPDATE approvals_requests SET status = 'used'
             WHERE id = ? AND token_id = ? AND digest = ? AND status = 'approved' AND decided_at > ?",
        )
        .bind(id)
        .bind(token_id)
        .bind(digest.as_slice())
        .bind(cutoff(now))
        .execute(&self.pool)
        .await
        .map_err(db)?;
        if spent.rows_affected() == 1 {
            return Ok(UseOutcome::Go);
        }
        let row: Option<Row> = sqlx::query_as(concat!(
            "SELECT ",
            columns!(),
            " FROM approvals_requests WHERE id = ? AND token_id = ? AND digest = ?"
        ))
        .bind(id)
        .bind(token_id)
        .bind(digest.as_slice())
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        Ok(match row.map(Approval::from).map(|a| a.status_at(now)) {
            Some(ApprovalStatus::Pending) => UseOutcome::Pending,
            Some(ApprovalStatus::Denied) => UseOutcome::Denied,
            _ => UseOutcome::Invalid,
        })
    }

    async fn list(&self, user_id: i64, limit: usize) -> Result<Vec<Approval>, DomainError> {
        let rows: Vec<Row> = sqlx::query_as(concat!(
            "SELECT ",
            columns!(),
            " FROM approvals_requests WHERE user_id = ? ORDER BY id DESC LIMIT ?"
        ))
        .bind(user_id)
        .bind(i64::try_from(limit).unwrap_or(i64::MAX))
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        Ok(rows.into_iter().map(Approval::from).collect())
    }

    async fn decide(
        &self,
        user_id: i64,
        id: i64,
        allow: bool,
        now: SystemTime,
    ) -> Result<Approval, DomainError> {
        let status = if allow { "approved" } else { "denied" };
        let row: Option<Row> = sqlx::query_as(concat!(
            "UPDATE approvals_requests SET status = ?, decided_at = ?
             WHERE id = ? AND user_id = ? AND status = 'pending' AND created_at > ?
             RETURNING ",
            columns!()
        ))
        .bind(status)
        .bind(unix(now))
        .bind(id)
        .bind(user_id)
        .bind(cutoff(now))
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        row.map(Approval::from)
            .ok_or_else(|| DomainError::NotFound("approval request".into()))
    }
}

#[cfg(test)]
mod tests;
