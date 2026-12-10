//! `GET /api/v1/apps/jobs/{id}/log`: a job's log as it is now.

use axum::Json;
use axum::extract::{Path, State};
use lar_domain::DomainError;
use lar_domain::apps::{JobId, JobLogLevel, JobLogLine};
use serde::Serialize;
use ts_rs::TS;

use super::AppJobsState;
use super::dto::JobDto;
use crate::apps::app::rfc3339;
use crate::error::ApiError;

/// How serious a job log line is.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum JobLogLevelDto {
    Info,
    Warn,
    Error,
}

/// One line of a job's log.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JobLogLineDto {
    /// Position in the job's log, from 1.
    #[ts(type = "number")]
    pub seq: u64,
    /// RFC 3339, UTC.
    pub at: String,
    pub level: JobLogLevelDto,
    /// English, as Docker and Compose print it.
    pub text: String,
}

impl From<JobLogLine> for JobLogLineDto {
    fn from(l: JobLogLine) -> Self {
        Self {
            seq: l.seq,
            at: rfc3339(l.at),
            level: match l.level {
                JobLogLevel::Info => JobLogLevelDto::Info,
                JobLogLevel::Warn => JobLogLevelDto::Warn,
                JobLogLevel::Error => JobLogLevelDto::Error,
            },
            text: l.text,
        }
    }
}

/// Body of `GET /api/v1/apps/jobs/{id}/log`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JobLogDto {
    pub job: JobDto,
    /// Oldest first; the oldest drop off past 2,000 lines.
    pub lines: Vec<JobLogLineDto>,
}

/// The job id from the path: a whole number, else 400 `invalid`.
pub(super) fn job_id(raw: &str) -> Result<JobId, DomainError> {
    raw.parse()
        .map(JobId)
        .map_err(|_| DomainError::Invalid("job id must be a number".into()))
}

/// The job with its kept lines; 404 `not_found` for a job this server run does not keep.
pub async fn handle(
    State(state): State<AppJobsState>,
    Path(id): Path<String>,
) -> Result<Json<JobLogDto>, ApiError> {
    let (job, lines) = state.job_log.execute(job_id(&id)?)?;
    Ok(Json(JobLogDto {
        job: job.into(),
        lines: lines.into_iter().map(Into::into).collect(),
    }))
}
