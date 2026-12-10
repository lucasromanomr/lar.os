use lar_domain::imports::{ImportJob, JobStatus};
use serde::Serialize;
use ts_rs::TS;

use super::{ImportFilterDto, ImportModeDto, OrganizeDto};
use crate::files::rfc3339;

/// Where a job is in its life.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum ImportStatusDto {
    Queued,
    Running,
    Done,
    Failed,
    Cancelled,
}

impl From<JobStatus> for ImportStatusDto {
    fn from(s: JobStatus) -> Self {
        match s {
            JobStatus::Queued => Self::Queued,
            JobStatus::Running => Self::Running,
            JobStatus::Done => Self::Done,
            JobStatus::Failed => Self::Failed,
            JobStatus::Cancelled => Self::Cancelled,
        }
    }
}

/// One import job with its progress, as lists and SSE events carry it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImportJobDto {
    #[ts(type = "number")]
    pub id: i64,
    pub source: String,
    pub destination: String,
    pub mode: ImportModeDto,
    pub filter: ImportFilterDto,
    pub organize: OrganizeDto,
    pub skip_duplicates: bool,
    pub status: ImportStatusDto,
    #[ts(type = "number")]
    pub files_total: u64,
    #[ts(type = "number")]
    pub files_done: u64,
    #[ts(type = "number")]
    pub files_skipped: u64,
    #[ts(type = "number")]
    pub files_failed: u64,
    #[ts(type = "number")]
    pub bytes_total: u64,
    #[ts(type = "number")]
    pub bytes_done: u64,
    /// Source path of the file being copied now.
    pub current_file: Option<String>,
    /// At most 50 messages, `path: reason`.
    pub errors: Vec<String>,
    /// RFC 3339, UTC.
    pub created_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

impl From<ImportJob> for ImportJobDto {
    fn from(job: ImportJob) -> Self {
        let r = job.request;
        let p = job.progress;
        Self {
            id: job.id,
            source: r.source.to_string(),
            destination: r.destination.to_string(),
            mode: r.mode.into(),
            filter: r.filter.into(),
            organize: r.organize.into(),
            skip_duplicates: r.skip_duplicates,
            status: job.status.into(),
            files_total: p.files_total,
            files_done: p.files_done,
            files_skipped: p.files_skipped,
            files_failed: p.files_failed,
            bytes_total: p.bytes_total,
            bytes_done: p.bytes_done,
            current_file: p.current,
            errors: p.errors,
            created_at: rfc3339(job.created_at),
            started_at: job.started_at.map(rfc3339),
            finished_at: job.finished_at.map(rfc3339),
        }
    }
}
