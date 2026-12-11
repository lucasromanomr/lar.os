//! Reads the current or last self-update and its log.

use axum::{Json, extract::State};
use lar_domain::updates::{InstallLogLine, InstallOutcome, InstallProgress, InstallStep};
use serde::Serialize;
use ts_rs::TS;

use super::UpdatesState;
use crate::apps::{JobLogLevelDto, JobLogLineDto};
use crate::error::ApiError;
use std::time::SystemTime;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

fn rfc3339(time: SystemTime) -> String {
    OffsetDateTime::from(time).format(&Rfc3339).unwrap_or_default()
}

/// Terminal outcome, or running until the installer finishes.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum UpdateOutcomeDto {
    Running,
    Succeeded,
    RolledBack,
    Failed,
}

impl From<InstallOutcome> for UpdateOutcomeDto {
    fn from(value: InstallOutcome) -> Self {
        match value {
            InstallOutcome::Running => Self::Running,
            InstallOutcome::Succeeded => Self::Succeeded,
            InstallOutcome::RolledBack => Self::RolledBack,
            InstallOutcome::Failed => Self::Failed,
        }
    }
}

/// Step shown to the owner.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum UpdateStepNameDto {
    Download,
    Verify,
    Install,
    Restart,
    Health,
    Rollback,
}

/// State of a step shown to the owner.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum UpdateStepStatusDto {
    Pending,
    Running,
    Done,
    Failed,
}

/// One step and its current state.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateStepDto {
    /// Localizable step identifier.
    pub name: UpdateStepNameDto,
    /// Whether the step has run and how it ended.
    pub status: UpdateStepStatusDto,
}

impl UpdateStepNameDto {
    fn range(self) -> (InstallStep, InstallStep) {
        match self {
            Self::Download => (InstallStep::Download, InstallStep::Download),
            Self::Verify => (InstallStep::Verify, InstallStep::Verify),
            Self::Install => (InstallStep::Prepare, InstallStep::Replace),
            Self::Restart => (InstallStep::Restart, InstallStep::Restart),
            Self::Health => (InstallStep::Health, InstallStep::Health),
            Self::Rollback => (InstallStep::Rollback, InstallStep::Rollback),
        }
    }

    fn status(self, state: &InstallProgress) -> UpdateStepStatusDto {
        use UpdateStepStatusDto::{Done, Failed, Pending, Running};
        let (first, last) = self.range();
        let rollback = state.rollback_from;
        if rollback.is_some_and(|step| (first..=last).contains(&step)) {
            return Failed;
        }
        let previous = if first == InstallStep::Rollback {
            state.step
        } else {
            rollback.unwrap_or(state.step)
        };
        if previous < first {
            return Pending;
        }
        if previous > last
            || matches!(
                state.outcome,
                InstallOutcome::Succeeded | InstallOutcome::RolledBack
            )
        {
            return Done;
        }
        if state.outcome == InstallOutcome::Failed {
            Failed
        } else {
            Running
        }
    }
}

/// Last install and the log retained across restarts.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateProgressDto {
    /// RFC 3339 start time and attempt identifier.
    pub started_at: String,
    /// Version before the update.
    pub from: Option<String>,
    /// Version the installer is trying to run.
    pub to: Option<String>,
    /// Version of the responding server.
    pub current_version: String,
    /// Steps in execution order. Recovery appears only if it was attempted.
    pub steps: Vec<UpdateStepDto>,
    /// Percentage of the archive downloaded, from 0 to 100.
    pub download_percent: u8,
    /// Recorded install result.
    pub outcome: UpdateOutcomeDto,
    /// RFC 3339 time when the attempt ended.
    pub finished_at: Option<String>,
    /// The last 200 action lines, oldest first.
    pub lines: Vec<JobLogLineDto>,
}

impl UpdateProgressDto {
    fn new(state: InstallProgress, log: Vec<InstallLogLine>, current_version: String) -> Self {
        use UpdateStepNameDto::{Download, Health, Install, Restart, Rollback, Verify};
        let steps = [Download, Verify, Install, Restart, Health, Rollback]
            .into_iter()
            .filter(|step| !matches!(step, Rollback) || state.step == InstallStep::Rollback)
            .map(|name| UpdateStepDto {
                name,
                status: name.status(&state),
            })
            .collect();
        Self {
            started_at: rfc3339(state.started_at),
            from: state.from.map(|v| v.to_string()),
            to: state.to.map(|v| v.to_string()),
            current_version,
            steps,
            download_percent: state.download_percent,
            outcome: state.outcome.into(),
            finished_at: state.finished_at.map(rfc3339),
            lines: log
                .into_iter()
                .map(|line| JobLogLineDto {
                    seq: line.seq,
                    at: rfc3339(line.at),
                    level: if line.error {
                        JobLogLevelDto::Error
                    } else {
                        JobLogLevelDto::Info
                    },
                    text: line.text,
                })
                .collect(),
        }
    }
}

/// `GET /api/v1/updates/progress`: JSON null before the first attempt.
pub async fn handle(State(state): State<UpdatesState>) -> Result<Json<Option<UpdateProgressDto>>, ApiError> {
    let current = state.progress.current_version();
    Ok(Json(state.progress.execute().await?.map(|(attempt, lines)| {
        UpdateProgressDto::new(attempt, lines, current.to_string())
    })))
}
