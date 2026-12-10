use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::files::RelativePath;
use lar_domain::imports::{
    ImportFilter, ImportJob, ImportJobId, ImportJobStore, ImportMode, ImportProgress, ImportRequest,
    JobStatus, KEPT_JOBS, Organize,
};
use sqlx::SqlitePool;

/// Job history in `imports_jobs`.
#[derive(Debug, Clone)]
pub struct SqliteImportJobStore {
    pool: SqlitePool,
}

impl SqliteImportJobStore {
    /// Uses the shared LarOS database.
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

/// The columns of [`Row`], as a literal so queries stay static strings.
macro_rules! columns {
    () => {
        "id, source, destination, mode, filter, organize, skip_duplicates, status, files_total, files_done, \
         files_skipped, files_failed, bytes_total, bytes_done, errors, created_at, started_at, finished_at"
    };
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    source: String,
    destination: String,
    mode: String,
    filter: String,
    organize: String,
    skip_duplicates: bool,
    status: String,
    files_total: i64,
    files_done: i64,
    files_skipped: i64,
    files_failed: i64,
    bytes_total: i64,
    bytes_done: i64,
    errors: String,
    created_at: i64,
    started_at: Option<i64>,
    finished_at: Option<i64>,
}

fn corrupt(what: impl std::fmt::Display) -> DomainError {
    DomainError::external("stored import job", what)
}

impl TryFrom<Row> for ImportJob {
    type Error = DomainError;

    fn try_from(r: Row) -> Result<Self, DomainError> {
        let mode = match r.mode.as_str() {
            "move" => ImportMode::Move,
            _ => ImportMode::Copy,
        };
        let filter = if r.filter == "media" {
            ImportFilter::Media
        } else {
            ImportFilter::All
        };
        let organize = if r.organize == "by-date" {
            Organize::ByDate
        } else {
            Organize::None
        };
        let request = ImportRequest {
            source: RelativePath::parse(&r.source).map_err(corrupt)?,
            destination: RelativePath::parse(&r.destination).map_err(corrupt)?,
            mode,
            filter,
            organize,
            skip_duplicates: r.skip_duplicates,
        };
        let n = |v: i64| u64::try_from(v).unwrap_or(0);
        Ok(Self {
            id: r.id,
            request,
            status: JobStatus::parse(&r.status).ok_or_else(|| corrupt(&r.status))?,
            progress: ImportProgress {
                files_total: n(r.files_total),
                files_done: n(r.files_done),
                files_skipped: n(r.files_skipped),
                files_failed: n(r.files_failed),
                bytes_total: n(r.bytes_total),
                bytes_done: n(r.bytes_done),
                current: None,
                errors: serde_json::from_str(&r.errors).map_err(corrupt)?,
            },
            created_at: time_of(r.created_at),
            started_at: r.started_at.map(time_of),
            finished_at: r.finished_at.map(time_of),
        })
    }
}

fn unix(t: SystemTime) -> i64 {
    let secs = t.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_secs();
    i64::try_from(secs).unwrap_or(i64::MAX)
}

fn time_of(secs: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(u64::try_from(secs).unwrap_or(0))
}

fn big(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl ImportJobStore for SqliteImportJobStore {
    async fn insert(&self, request: &ImportRequest, now: SystemTime) -> Result<ImportJob, DomainError> {
        let mut tx = self.pool.begin().await.map_err(db)?;
        let row: Row = sqlx::query_as(concat!(
            "INSERT INTO imports_jobs (source, destination, mode, filter, organize, skip_duplicates, status, created_at)
             VALUES (?, ?, ?, ?, ?, ?, 'queued', ?) RETURNING ",
            columns!()
        ))
        .bind(request.source.as_str())
        .bind(request.destination.as_str())
        .bind(match request.mode {
            ImportMode::Copy => "copy",
            ImportMode::Move => "move",
        })
        .bind(match request.filter {
            ImportFilter::All => "all",
            ImportFilter::Media => "media",
        })
        .bind(match request.organize {
            Organize::None => "none",
            Organize::ByDate => "by-date",
        })
        .bind(request.skip_duplicates)
        .bind(unix(now))
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        sqlx::query(
            "DELETE FROM imports_jobs WHERE status IN ('done', 'failed', 'cancelled') AND id NOT IN
               (SELECT id FROM imports_jobs WHERE status IN ('done', 'failed', 'cancelled') ORDER BY id DESC LIMIT ?)",
        )
        .bind(i64::try_from(KEPT_JOBS).unwrap_or(i64::MAX))
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        row.try_into()
    }

    async fn save(&self, job: &ImportJob) -> Result<(), DomainError> {
        let p = &job.progress;
        let errors = serde_json::to_string(&p.errors).map_err(|e| DomainError::external("import job", e))?;
        sqlx::query(
            "UPDATE imports_jobs SET status = ?, files_total = ?, files_done = ?, files_skipped = ?,
               files_failed = ?, bytes_total = ?, bytes_done = ?, errors = ?, started_at = ?, finished_at = ?
             WHERE id = ?",
        )
        .bind(job.status.as_str())
        .bind(big(p.files_total))
        .bind(big(p.files_done))
        .bind(big(p.files_skipped))
        .bind(big(p.files_failed))
        .bind(big(p.bytes_total))
        .bind(big(p.bytes_done))
        .bind(errors)
        .bind(job.started_at.map(unix))
        .bind(job.finished_at.map(unix))
        .bind(job.id)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn get(&self, id: ImportJobId) -> Result<Option<ImportJob>, DomainError> {
        let row: Option<Row> =
            sqlx::query_as(concat!("SELECT ", columns!(), " FROM imports_jobs WHERE id = ?"))
                .bind(id)
                .fetch_optional(&self.pool)
                .await
                .map_err(db)?;
        row.map(TryInto::try_into).transpose()
    }

    async fn list(&self) -> Result<Vec<ImportJob>, DomainError> {
        let rows: Vec<Row> = sqlx::query_as(concat!(
            "SELECT ",
            columns!(),
            " FROM imports_jobs ORDER BY id DESC"
        ))
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        rows.into_iter().map(TryInto::try_into).collect()
    }

    async fn fail_unfinished(&self, now: SystemTime) -> Result<u64, DomainError> {
        let done = sqlx::query(
            "UPDATE imports_jobs SET status = 'failed', finished_at = ?,
               errors = json_insert(errors, '$[#]', 'interrupted by a server restart')
             WHERE status IN ('queued', 'running')",
        )
        .bind(unix(now))
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(done.rows_affected())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> ImportRequest {
        ImportRequest::new(
            RelativePath::parse("Volumes/Card").unwrap(),
            RelativePath::parse("Photos").unwrap(),
            ImportMode::Move,
            ImportFilter::Media,
            Organize::ByDate,
            true,
        )
        .unwrap()
    }

    #[tokio::test]
    async fn round_trips_a_job() {
        let store = SqliteImportJobStore::new(crate::db::memory().await.unwrap());
        let now = time_of(1_700_000_000);
        let mut job = store.insert(&request(), now).await.unwrap();
        assert_eq!(job.status, JobStatus::Queued);
        assert_eq!(job.request, request());
        job.status = JobStatus::Done;
        job.progress.files_done = 3;
        job.progress.bytes_done = 1 << 40;
        job.progress.fail("a.jpg: broken".into());
        job.started_at = Some(now);
        job.finished_at = Some(now);
        store.save(&job).await.unwrap();
        assert_eq!(store.get(job.id).await.unwrap(), Some(job.clone()));
        assert_eq!(store.get(job.id + 1).await.unwrap(), None);
    }

    #[tokio::test]
    async fn keeps_the_last_finished_jobs_and_every_open_one() {
        let store = SqliteImportJobStore::new(crate::db::memory().await.unwrap());
        let now = time_of(1_700_000_000);
        let open = store.insert(&request(), now).await.unwrap();
        for _ in 0..KEPT_JOBS + 5 {
            let mut job = store.insert(&request(), now).await.unwrap();
            job.status = JobStatus::Done;
            store.save(&job).await.unwrap();
        }
        store.insert(&request(), now).await.unwrap();
        let jobs = store.list().await.unwrap();
        assert_eq!(jobs.len(), KEPT_JOBS + 2);
        assert!(jobs.iter().any(|j| j.id == open.id));
    }

    #[tokio::test]
    async fn a_restart_fails_open_jobs() {
        let store = SqliteImportJobStore::new(crate::db::memory().await.unwrap());
        let now = time_of(1_700_000_000);
        let job = store.insert(&request(), now).await.unwrap();
        assert_eq!(store.fail_unfinished(now).await.unwrap(), 1);
        let job = store.get(job.id).await.unwrap().unwrap();
        assert_eq!(job.status, JobStatus::Failed);
        assert_eq!(job.progress.errors, ["interrupted by a server restart"]);
    }
}
