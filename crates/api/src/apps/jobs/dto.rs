//! DTOs shared by the job handlers.

use std::collections::BTreeMap;

use axum::Json;
use axum::http::StatusCode;
use lar_application::apps::JobTicket;
use lar_domain::apps::{Job, JobKind, JobPhase};
use serde::Serialize;
use ts_rs::TS;

/// Answer of every route that starts a job: `202 { jobId, appId }`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JobTicketDto {
    #[ts(type = "number")]
    pub job_id: u64,
    pub app_id: String,
}

impl From<JobTicket> for JobTicketDto {
    fn from(ticket: JobTicket) -> Self {
        Self {
            job_id: ticket.job_id.0,
            app_id: ticket.app_id.to_string(),
        }
    }
}

impl JobTicketDto {
    /// The `202 Accepted` response for a started job.
    pub fn accepted(ticket: JobTicket) -> (StatusCode, Json<Self>) {
        (StatusCode::ACCEPTED, Json(ticket.into()))
    }
}

#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum JobKindDto {
    Install,
    Update,
    Rollback,
    Remove,
    Reconfigure,
}

/// Where a job is; `done` and `failed` are final.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum JobPhaseDto {
    Queued,
    Pulling,
    Starting,
    RollingBack,
    Removing,
    Done,
    Failed,
}

/// A snapshot of one job.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JobDto {
    #[ts(type = "number")]
    pub id: u64,
    pub app_id: String,
    pub kind: JobKindDto,
    pub phase: JobPhaseDto,
    /// From 0 to 1.
    pub progress: f32,
    #[ts(type = "number")]
    pub bytes_done: u64,
    #[ts(type = "number")]
    pub bytes_total: u64,
    pub message: String,
    /// Why the job failed, in English for logs and developers.
    pub error: Option<String>,
    /// The failure's code, worded by the UI in the user's language.
    pub error_code: Option<String>,
    /// Values for the translated failure text.
    #[ts(type = "Record<string, string>")]
    pub error_params: BTreeMap<String, String>,
}

impl From<Job> for JobDto {
    fn from(j: Job) -> Self {
        Self {
            id: j.id.0,
            app_id: j.app_id.to_string(),
            kind: match j.kind {
                JobKind::Install => JobKindDto::Install,
                JobKind::Update => JobKindDto::Update,
                JobKind::Rollback => JobKindDto::Rollback,
                JobKind::Remove => JobKindDto::Remove,
                JobKind::Reconfigure => JobKindDto::Reconfigure,
            },
            phase: match j.phase {
                JobPhase::Queued => JobPhaseDto::Queued,
                JobPhase::Pulling => JobPhaseDto::Pulling,
                JobPhase::Starting => JobPhaseDto::Starting,
                JobPhase::RollingBack => JobPhaseDto::RollingBack,
                JobPhase::Removing => JobPhaseDto::Removing,
                JobPhase::Done => JobPhaseDto::Done,
                JobPhase::Failed => JobPhaseDto::Failed,
            },
            progress: j.progress,
            bytes_done: j.bytes_done,
            bytes_total: j.bytes_total,
            message: j.message,
            error: j.error,
            error_code: j.error_code.map(str::to_owned),
            error_params: j
                .error_params
                .into_iter()
                .map(|(k, v)| (k.to_owned(), v))
                .collect(),
        }
    }
}
